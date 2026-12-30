//! Discovery socket and the problems it reports.

use std::io::{Error, ErrorKind};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 77, 77);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Start,
    Send,
    Receive,
}

/// Why this computer cannot find, or be found by, other computers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub stage: Stage,
    pub detail: String,
    /// True when macOS refused local network traffic.
    pub local_network_access: bool,
}

impl Problem {
    pub fn new(stage: Stage, error: &Error, macos: bool) -> Self {
        let refused = matches!(
            error.kind(),
            ErrorKind::HostUnreachable
                | ErrorKind::NetworkUnreachable
                | ErrorKind::PermissionDenied
        );
        Self {
            stage,
            detail: error.to_string(),
            local_network_access: macos && stage == Stage::Send && refused,
        }
    }

    pub fn here(stage: Stage, error: &Error) -> Self {
        Self::new(stage, error, cfg!(target_os = "macos"))
    }
}

/// Timeouts, interrupts, and single bad datagrams are expected while listening.
pub fn receive_failed(error: &Error) -> bool {
    // WSAEMSGSIZE: Windows reports an oversized datagram this way.
    let oversized = error.raw_os_error() == Some(10040);
    !oversized
        && !matches!(
            error.kind(),
            ErrorKind::WouldBlock
                | ErrorKind::TimedOut
                | ErrorKind::Interrupted
                | ErrorKind::ConnectionReset
        )
}

pub fn open(port: u16) -> std::io::Result<UdpSocket> {
    let socket = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    )?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())?;
    socket.set_broadcast(true)?;
    // Copies on this computer find each other over loopback.
    let _ = socket.join_multicast_v4(&GROUP, &Ipv4Addr::LOCALHOST);
    socket.set_multicast_loop_v4(true)?;
    socket.set_multicast_ttl_v4(1)?;
    let socket: UdpSocket = socket.into();
    socket.set_read_timeout(Some(Duration::from_millis(200)))?;
    Ok(socket)
}

/// Joins the discovery group on the local network interface.
pub fn join(socket: &UdpSocket, lan: Ipv4Addr) -> std::io::Result<()> {
    match socket.join_multicast_v4(&GROUP, &lan) {
        Err(error) if error.kind() != ErrorKind::AddrInUse => Err(error),
        _ => Ok(()),
    }
}

fn multicast(
    socket: &UdpSocket,
    bytes: &[u8],
    port: u16,
    interface: Ipv4Addr,
) -> std::io::Result<()> {
    socket2::SockRef::from(socket).set_multicast_if_v4(&interface)?;
    socket.send_to(bytes, (GROUP, port)).map(drop)
}

/// Announces this machine. Fails only when neither local network send went out.
pub fn announce(socket: &UdpSocket, bytes: &[u8], port: u16, lan: Ipv4Addr) -> std::io::Result<()> {
    announce_to(socket, bytes, port, lan, Ipv4Addr::BROADCAST)
}

pub fn announce_to(
    socket: &UdpSocket,
    bytes: &[u8],
    port: u16,
    lan: Ipv4Addr,
    broadcast: Ipv4Addr,
) -> std::io::Result<()> {
    let group = multicast(socket, bytes, port, lan);
    if lan != Ipv4Addr::LOCALHOST {
        let _ = multicast(socket, bytes, port, Ipv4Addr::LOCALHOST);
    }
    let everyone = socket.send_to(bytes, (broadcast, port)).map(drop);
    match group {
        Ok(()) => Ok(()),
        Err(error) => everyone.map_err(|_| error),
    }
}
