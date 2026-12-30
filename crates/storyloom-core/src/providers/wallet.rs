//! Venice wallet sign-in with x402 Sign-In-With-X proofs.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use k256::ecdsa::SigningKey;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::json;
use sha2::Digest;
use sha3::Keccak256;

use super::{endpoint, now, post_json, quick, read_json, text, Connection};
use crate::error::{Error, Result};
use crate::network::channel;
use crate::paths::AppPaths;

const VENICE: &str = "https://api.venice.ai/api/v1";
const BASE58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(value: &str) -> Option<Vec<u8>> {
    let value = value.strip_prefix("0x").unwrap_or(value);
    if value.len() % 2 != 0 || !value.is_ascii() {
        return None;
    }
    (0..value.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&value[index..index + 2], 16).ok())
        .collect()
}

fn base58(bytes: &[u8]) -> String {
    let mut digits: Vec<u8> = Vec::new();
    for byte in bytes {
        let mut carry = u32::from(*byte);
        for digit in digits.iter_mut() {
            carry += u32::from(*digit) << 8;
            *digit = (carry % 58) as u8;
            carry /= 58;
        }
        while carry > 0 {
            digits.push((carry % 58) as u8);
            carry /= 58;
        }
    }
    let zeros = bytes.iter().take_while(|byte| **byte == 0).count();
    std::iter::repeat(0)
        .take(zeros)
        .chain(digits.into_iter().rev())
        .map(|digit| BASE58[usize::from(digit)] as char)
        .collect()
}

fn unbase58(value: &str) -> Option<Vec<u8>> {
    let mut bytes: Vec<u8> = Vec::new();
    for ch in value.bytes() {
        let mut carry = BASE58.iter().position(|item| *item == ch)? as u32;
        for byte in bytes.iter_mut() {
            carry += u32::from(*byte) * 58;
            *byte = carry as u8;
            carry >>= 8;
        }
        while carry > 0 {
            bytes.push(carry as u8);
            carry >>= 8;
        }
    }
    let zeros = value.bytes().take_while(|ch| *ch == b'1').count();
    Some(
        std::iter::repeat(0)
            .take(zeros)
            .chain(bytes.into_iter().rev())
            .collect(),
    )
}

fn keccak(bytes: &[u8]) -> Vec<u8> {
    Keccak256::digest(bytes).to_vec()
}

/// An ISO 8601 UTC time for Unix seconds.
pub(crate) fn iso_time(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64 + 719_468;
    let rest = seconds % 86_400;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.000Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

pub(crate) enum Wallet {
    Base(SigningKey),
    Solana(Ed25519KeyPair),
}

impl Wallet {
    pub fn read(method: &str, key: &str) -> Result<Self> {
        let key = key.trim();
        if method == "x402_solana" {
            let bytes = if key.starts_with('[') {
                serde_json::from_str::<Vec<u8>>(key).ok()
            } else {
                unbase58(key)
            }
            .filter(|bytes| matches!(bytes.len(), 32 | 64))
            .ok_or_else(|| {
                Error::msg("enter a Solana private key in base58 or as a keypair list")
            })?;
            let pair = Ed25519KeyPair::from_seed_unchecked(&bytes[..32])
                .map_err(|_| Error::msg("that Solana private key is not valid"))?;
            return Ok(Self::Solana(pair));
        }
        unhex(key)
            .and_then(|bytes| SigningKey::from_slice(&bytes).ok())
            .map(Self::Base)
            .ok_or_else(|| Error::msg("enter a Base wallet private key of 64 hex characters"))
    }

    pub fn address(&self) -> String {
        match self {
            Self::Base(key) => {
                let point = key.verifying_key().to_sec1_point(false);
                let lower = hex(&keccak(&point.as_bytes()[1..])[12..]);
                let hash = hex(&keccak(lower.as_bytes()));
                let checked: String = lower
                    .chars()
                    .zip(hash.chars())
                    .map(|(ch, digit)| {
                        if digit >= '8' {
                            ch.to_ascii_uppercase()
                        } else {
                            ch
                        }
                    })
                    .collect();
                format!("0x{checked}")
            }
            Self::Solana(pair) => base58(pair.public_key().as_ref()),
        }
    }

    pub fn sign(&self, message: &str) -> String {
        match self {
            Self::Base(key) => {
                let mut prefixed =
                    format!("\x19Ethereum Signed Message:\n{}", message.len()).into_bytes();
                prefixed.extend_from_slice(message.as_bytes());
                let (signature, recovery) = key.sign_prehash_recoverable(&keccak(&prefixed));
                let mut bytes = signature.to_bytes().to_vec();
                bytes.push(27 + recovery.to_byte());
                format!("0x{}", hex(&bytes))
            }
            Self::Solana(pair) => base58(pair.sign(message.as_bytes()).as_ref()),
        }
    }

    /// A fresh SIGN-IN-WITH-X header for one request.
    pub fn proof(&self, uri: &str) -> Result<String> {
        let (account, chain, reference, kind) = match self {
            Self::Base(_) => ("Ethereum", "eip155:8453", "8453", "eip191"),
            Self::Solana(_) => (
                "Solana",
                "solana:5eykt4UsFv8P8NJdTREpY1vzqKqZKvdp",
                "5eykt4UsFv8P8NJdTREpY1vzqKqZKvdp",
                "ed25519",
            ),
        };
        let address = self.address();
        let statement = "Sign in to Venice AI";
        let nonce = hex(&channel::random()?[..16]);
        let issued = now();
        let issued_at = iso_time(issued);
        let expires = iso_time(issued + 300);
        let message = format!(
            "api.venice.ai wants you to sign in with your {account} account:\n{address}\n\n{statement}\n\nURI: {uri}\nVersion: 1\nChain ID: {reference}\nNonce: {nonce}\nIssued At: {issued_at}\nExpiration Time: {expires}"
        );
        let body = json!({
            "domain": "api.venice.ai",
            "address": address,
            "statement": statement,
            "uri": uri,
            "version": "1",
            "chainId": chain,
            "type": kind,
            "nonce": nonce,
            "issuedAt": issued_at,
            "expirationTime": expires,
            "signature": self.sign(&message),
        });
        Ok(STANDARD.encode(body.to_string()))
    }
}

/// Creates a Venice inference key from a wallet that stakes VVV, then drops the wallet key.
pub(crate) fn mint_venice_key(paths: &AppPaths, connection: &mut Connection) -> Result<()> {
    let wallet = Wallet::read("x402_base", connection.get("wallet_key"))?;
    let address = wallet.address();
    let client = quick()?;
    let url = endpoint(paths, &format!("{VENICE}/api_keys/generate_web3_key"))?;
    let request = read_json(
        client.get(format!("{url}?address={address}&apiKeyType=INFERENCE")),
        &[],
    )?;
    let token = text(&request, "/data/token");
    let message = text(&request, "/data/message");
    if token.is_empty()
        || !message.starts_with("Venice API key request")
        || !message.contains("Key type: INFERENCE")
    {
        return Err(Error::msg("Venice sent an unexpected key request"));
    }
    let minted = read_json(
        post_json(
            &client,
            &url,
            &json!({
                "address": address,
                "signature": wallet.sign(message),
                "token": token,
                "apiKeyType": "INFERENCE",
                "description": super::APP_NAME
            }),
        ),
        &[],
    )?;
    let key = text(&minted, "/data/apiKey");
    if key.is_empty() {
        return Err(Error::msg("Venice did not return an API key"));
    }
    connection.values.clear();
    connection.access_token = key.to_string();
    connection.account = address;
    Ok(())
}
