/// The text a keypad key produces. Unused until [`KeyEvent`] carries text.
/// @RESTORE(KeyEvent::text)
#[cfg(any())]
fn keypad_text(key: Code) -> Option<char> {
    Some(match key {
        Code::Keypad(KeypadCode::Digit(n)) => (b'0' + n) as char,
        Code::Keypad(KeypadCode::Equal) => '=',
        Code::Keypad(KeypadCode::Multiply) => '*',
        Code::Keypad(KeypadCode::Plus) => '+',
        Code::Keypad(KeypadCode::Minus) => '-',
        Code::Keypad(KeypadCode::Decimal) => '.',
        Code::Keypad(KeypadCode::Divide) => '/',
        Code::Keypad(KeypadCode::Comma) => ',',
        _ => return None,
    })
}

/// Unused until the kitty alternate key codes are represented on
/// [`KeyEvent`]. @RESTORE(KeyEvent::{shifted_key,base_key})
#[cfg(any())]
fn printable_char(code: i32) -> Option<char> {
    let c = char::from_u32(code as u32)?;
    (!c.is_control()).then_some(c)
}


// ---- Device attributes ---------------------------------------------------
// @RESTORE(Event::{Primary,Secondary,Tertiary}DeviceAttributes)

#[cfg(any())]
fn parse_primary_dev_attrs(pa: Params) -> Event {
    // Only whole (non-subparameter) params are attributes.
    let attrs =
        pa.0.iter()
            .filter(|p| !p.has_more)
            .map(|p| p.get_or(0) as u16)
            .collect();
    Event::PrimaryDeviceAttributes(attrs)
}

#[cfg(any())]
fn parse_secondary_dev_attrs(pa: Params) -> Event {
    let attrs =
        pa.0.iter()
            .filter(|p| !p.has_more)
            .map(|p| p.get_or(0) as u16)
            .collect();
    Event::SecondaryDeviceAttributes(attrs)
}

#[cfg(any())]
fn parse_tertiary_dev_attrs(data: &[u8]) -> Event {
    // The response is a 4-digit hexadecimal number.
    match hex_decode(data) {
        Some(bytes) => Event::TertiaryDeviceAttributes(bytes),
        None => unknown_dcs(data),
    }
}

// ---- Termcap ---------------------------------------------------------------

/// Parses an XTGETTCAP response payload: `;`-separated `<hex name>=<hex
/// value>` pairs, decoded into a `name=value;name=value` capability string.
/// @RESTORE(Event::Capability): also needs a hex_decode helper.
#[cfg(any())]
fn parse_termcap(data: &[u8]) -> Event {
    if data.is_empty() {
        return Event::Capability(String::new());
    }

    let mut tc = String::new();
    for s in data.split(|&c| c == b';') {
        let mut parts = s.splitn(2, |&c| c == b'=');
        let Some(name) = parts.next().and_then(hex_decode) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }

        let value = parts.next().and_then(hex_decode).unwrap_or_default();

        if !tc.is_empty() {
            tc.push(';');
        }
        tc.push_str(&String::from_utf8_lossy(&name));
        if !value.is_empty() {
            tc.push('=');
            tc.push_str(&String::from_utf8_lossy(&value));
        }
    }

    Event::Capability(tc)
}
