use std::fmt::Write;

use super::CredentialStoreError;

const PREFIX: &str = "loom-hex:";
const MAX_COMMAND_LINE_BYTES: usize = 4_000;
const HEX_RADIX: u32 = 16;
const HEX_DIGITS_PER_BYTE: usize = 2;

pub(super) fn add_command(
    service: &str,
    account: &str,
    secret: &str,
) -> Result<String, CredentialStoreError> {
    let mut command = format!("add-generic-password -U -s {service} -a {account} -w {PREFIX}");

    if command.len() + secret.len() * HEX_DIGITS_PER_BYTE >= MAX_COMMAND_LINE_BYTES {
        return Err(CredentialStoreError::SecretTooLong);
    }

    for byte in secret.bytes() {
        write!(command, "{byte:02x}").map_err(|_| CredentialStoreError::Keyring)?;
    }
    command.push('\n');

    Ok(command)
}

pub(super) fn decode(output: &[u8]) -> Result<String, CredentialStoreError> {
    let output = output.strip_suffix(b"\n").unwrap_or(output);
    let digits = output
        .strip_prefix(PREFIX.as_bytes())
        .filter(|digits| digits.len().is_multiple_of(HEX_DIGITS_PER_BYTE))
        .ok_or(CredentialStoreError::Keyring)?;
    let bytes = digits
        .chunks(HEX_DIGITS_PER_BYTE)
        .map(decode_byte)
        .collect::<Option<Vec<u8>>>()
        .ok_or(CredentialStoreError::Keyring)?;

    String::from_utf8(bytes).map_err(|_| CredentialStoreError::Keyring)
}

fn decode_byte(pair: &[u8]) -> Option<u8> {
    let value = pair.iter().try_fold(0, |value, &digit| {
        char::from(digit)
            .to_digit(HEX_RADIX)
            .map(|digit| value * HEX_RADIX + digit)
    })?;

    u8::try_from(value).ok()
}
