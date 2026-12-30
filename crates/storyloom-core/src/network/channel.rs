//! Encrypted, authenticated connections between two copies of the app.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha2::{Digest, Sha256};
use snow::{Builder, HandshakeState, StatelessTransportState};

use crate::error::{Error, Result};

const NOISE: &str = "Noise_XX_25519_ChaChaPoly_SHA256";
const PROLOGUE: &[u8] = b"drph-local-executor-1";
const FRAME: usize = 65_535;
const CHUNK: usize = FRAME - 17;
pub const MAX_MESSAGE: usize = 256 * 1024 * 1024;
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

fn noise(error: snow::Error) -> Error {
    Error::msg(format!("secure connection failed: {error}"))
}

fn builder() -> Builder<'static> {
    Builder::new(NOISE.parse().expect("valid noise pattern"))
}

pub fn keypair() -> Result<(Vec<u8>, Vec<u8>)> {
    let pair = builder().generate_keypair().map_err(noise)?;
    Ok((pair.private, pair.public))
}

pub fn random() -> Result<Vec<u8>> {
    Ok(keypair()?.0)
}

pub fn encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

pub fn decode(text: &str) -> Result<Vec<u8>> {
    STANDARD
        .decode(text)
        .map_err(|_| Error::msg("invalid encoded data"))
}

pub fn digest(parts: &[&[u8]]) -> Vec<u8> {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    hash.finalize().to_vec()
}

pub fn machine_id(public: &[u8]) -> String {
    digest(&[public])[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Only private, link-local, and loopback addresses belong to the local network.
pub fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => {
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return is_local(IpAddr::V4(mapped));
            }
            let first = ip.segments()[0];
            ip.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    }
}

/// Reads `host` or `host:port` and keeps only a local-network address.
pub fn local_address(text: &str, default_port: u16) -> Result<SocketAddr> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::msg("enter the local address of the other machine"));
    }
    let found = if let Ok(address) = text.parse::<SocketAddr>() {
        vec![address]
    } else if let Ok(ip) = text.parse::<IpAddr>() {
        vec![SocketAddr::new(ip, default_port)]
    } else {
        let host = if text.contains(':') {
            text.to_string()
        } else {
            format!("{text}:{default_port}")
        };
        host.to_socket_addrs()
            .map_err(|_| Error::msg(format!("{text} is not a valid address")))?
            .collect()
    };
    found
        .into_iter()
        .find(|address| address.is_ipv4() && is_local(address.ip()))
        .ok_or_else(|| Error::msg("use an address on the local network"))
}

/// The address this machine uses on the local network. Connecting UDP sends nothing.
pub fn own_ip() -> Ipv4Addr {
    std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| {
            socket.connect((Ipv4Addr::new(192, 168, 0, 1), 9))?;
            socket.local_addr()
        })
        .ok()
        .and_then(|address| match address.ip() {
            IpAddr::V4(ip) if is_local(IpAddr::V4(ip)) => Some(ip),
            _ => None,
        })
        .unwrap_or(Ipv4Addr::LOCALHOST)
}

fn write_frame(stream: &mut TcpStream, bytes: &[u8]) -> Result<()> {
    let mut frame = Vec::with_capacity(bytes.len() + 2);
    frame.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    frame.extend_from_slice(bytes);
    stream.write_all(&frame)?;
    Ok(())
}

fn read_frame(stream: &mut TcpStream, buffer: &mut [u8]) -> Result<usize> {
    let mut size = [0_u8; 2];
    stream.read_exact(&mut size)?;
    let size = u16::from_be_bytes(size) as usize;
    stream.read_exact(&mut buffer[..size])?;
    Ok(size)
}

pub struct Channel {
    pub reader: Reader,
    pub writer: Writer,
    pub remote_key: Vec<u8>,
    pub handshake: Vec<u8>,
}

pub struct Reader {
    stream: TcpStream,
    state: Arc<StatelessTransportState>,
    nonce: u64,
    buffer: Vec<u8>,
    plain: Vec<u8>,
}

#[derive(Clone)]
pub struct Writer {
    inner: Arc<Mutex<WriterState>>,
    stream: Arc<TcpStream>,
}

struct WriterState {
    stream: TcpStream,
    state: Arc<StatelessTransportState>,
    nonce: u64,
    buffer: Vec<u8>,
}

pub fn handshake(mut stream: TcpStream, private: &[u8], initiator: bool) -> Result<Channel> {
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let builder = builder()
        .local_private_key(private)
        .and_then(|builder| builder.prologue(PROLOGUE))
        .map_err(noise)?;
    let mut state: HandshakeState = if initiator {
        builder.build_initiator()
    } else {
        builder.build_responder()
    }
    .map_err(noise)?;
    let mut buffer = vec![0_u8; FRAME];
    let mut plain = vec![0_u8; FRAME];
    while !state.is_handshake_finished() {
        if state.is_my_turn() {
            let size = state.write_message(&[], &mut buffer).map_err(noise)?;
            write_frame(&mut stream, &buffer[..size])?;
        } else {
            let size = read_frame(&mut stream, &mut buffer)?;
            state
                .read_message(&buffer[..size], &mut plain)
                .map_err(noise)?;
        }
    }
    let remote_key = state
        .get_remote_static()
        .ok_or_else(|| Error::msg("the other machine sent no identity"))?
        .to_vec();
    let handshake = state.get_handshake_hash().to_vec();
    let state = Arc::new(state.into_stateless_transport_mode().map_err(noise)?);
    let writer = Writer {
        stream: Arc::new(stream.try_clone()?),
        inner: Arc::new(Mutex::new(WriterState {
            stream: stream.try_clone()?,
            state: state.clone(),
            nonce: 0,
            buffer: vec![0_u8; FRAME],
        })),
    };
    Ok(Channel {
        reader: Reader {
            stream,
            state,
            nonce: 0,
            buffer,
            plain,
        },
        writer,
        remote_key,
        handshake,
    })
}

impl Writer {
    pub fn send<T: Serialize>(&self, message: &T) -> Result<()> {
        let bytes = serde_json::to_vec(message)?;
        if bytes.len() > MAX_MESSAGE {
            return Err(Error::msg("this job is too large to send"));
        }
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let state = &mut *guard;
        let mut chunks = bytes.chunks(CHUNK).peekable();
        let mut plain = Vec::with_capacity(CHUNK + 1);
        while let Some(chunk) = chunks.next() {
            plain.clear();
            plain.push(u8::from(chunks.peek().is_some()));
            plain.extend_from_slice(chunk);
            let size = state
                .state
                .write_message(state.nonce, &plain, &mut state.buffer)
                .map_err(noise)?;
            state.nonce += 1;
            write_frame(&mut state.stream, &state.buffer[..size])?;
        }
        Ok(())
    }

    pub fn close(&self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

impl Reader {
    pub fn peer_addr(&self) -> Result<SocketAddr> {
        Ok(self.stream.peer_addr()?)
    }

    pub fn set_timeout(&self, timeout: Option<Duration>) -> Result<()> {
        self.stream.set_read_timeout(timeout)?;
        Ok(())
    }

    pub fn receive<T: DeserializeOwned>(&mut self, limit: usize) -> Result<T> {
        let mut bytes = Vec::new();
        loop {
            let size = read_frame(&mut self.stream, &mut self.buffer)?;
            let size = self
                .state
                .read_message(self.nonce, &self.buffer[..size], &mut self.plain)
                .map_err(noise)?;
            self.nonce += 1;
            let Some((&more, chunk)) = self.plain[..size].split_first() else {
                return Err(Error::msg("the other machine sent an empty message"));
            };
            if bytes.len() + chunk.len() > limit {
                return Err(Error::msg("the other machine sent too much data"));
            }
            bytes.extend_from_slice(chunk);
            if more == 0 {
                break;
            }
        }
        Ok(serde_json::from_slice(&bytes)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn channels_carry_large_messages_and_check_limits() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (server_private, server_public) = keypair().unwrap();
        let (client_private, client_public) = keypair().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut channel = handshake(stream, &server_private, false).unwrap();
            assert_eq!(channel.remote_key, client_public);
            let text: String = channel.reader.receive(MAX_MESSAGE).unwrap();
            assert_eq!(text.len(), 200_000);
            channel.writer.send(&"ok").unwrap();
            channel.writer.send(&"x".repeat(100)).unwrap();
            assert!(channel.reader.receive::<String>(10).is_err());
            channel.handshake
        });
        let mut channel =
            handshake(TcpStream::connect(address).unwrap(), &client_private, true).unwrap();
        assert_eq!(channel.remote_key, server_public);
        channel.writer.send(&"y".repeat(200_000)).unwrap();
        channel
            .reader
            .set_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        assert_eq!(channel.reader.receive::<String>(100).unwrap(), "ok");
        assert!(channel.reader.receive::<String>(10).is_err());
        channel.writer.close();
        assert_eq!(server.join().unwrap(), channel.handshake);
    }

    #[test]
    fn only_local_addresses_are_used() {
        for ip in [
            "192.168.1.2",
            "10.0.0.1",
            "172.16.0.1",
            "169.254.1.1",
            "127.0.0.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:192.168.0.2",
        ] {
            assert!(is_local(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "2001:db8::1", "::ffff:8.8.8.8"] {
            assert!(!is_local(ip.parse().unwrap()), "{ip}");
        }
        assert_eq!(local_address("192.168.1.2", 5).unwrap().port(), 5);
        assert_eq!(local_address("192.168.1.2:7", 5).unwrap().port(), 7);
        assert_eq!(local_address("localhost", 5).unwrap().port(), 5);
        assert_eq!(local_address("localhost:9", 5).unwrap().port(), 9);
        assert!(local_address("", 5).is_err());
        assert!(local_address("8.8.8.8", 5).is_err());
        assert!(local_address("bad host:x", 5).is_err());
        assert!(is_local(IpAddr::V4(own_ip())));
        assert_eq!(decode(&encode(b"abc")).unwrap(), b"abc");
        assert!(decode("***").is_err());
        assert_eq!(machine_id(b"key").len(), 16);
    }
}
