//! One HTTP POST can carry notices and one answer. A blank line delivers
//! the event. Waiting for EOF would hang on a server that keeps it open.

use serde_json::Value as Json;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Invalid {
    MessageLimit,
    StreamLimit,
    Malformed,
}

pub(super) struct Events {
    remaining: usize,
    max_message: usize,
    first: bool,
    after_cr: bool,
    line: Vec<u8>,
    data: Vec<u8>,
}

impl Events {
    pub(super) fn new(max_message: usize, max_stream: usize) -> Self {
        Self {
            remaining: max_stream,
            max_message,
            first: true,
            after_cr: false,
            line: Vec::new(),
            data: Vec::new(),
        }
    }

    /// Charge even comments and empty events against the POST budget.
    /// Stop at the first reply, independent of the HTTP chunk boundaries.
    pub(super) fn feed(
        &mut self,
        chunk: &[u8],
        mut notice: impl FnMut(&str),
    ) -> Result<Option<Json>, Invalid> {
        for &byte in chunk {
            self.remaining = self.remaining.checked_sub(1).ok_or(Invalid::StreamLimit)?;
            let skip = self.after_cr && byte == b'\n';
            self.after_cr = byte == b'\r';
            if skip {
                continue;
            }
            if matches!(byte, b'\r' | b'\n') {
                if let Some(message) = self.end_line()? {
                    if let Some(method) = message.get("method") {
                        // An upstream request needs a reply we cannot supply.
                        if message.get("id").is_some()
                            || message.get("error").is_some()
                            || message.get("result").is_some()
                        {
                            return Err(Invalid::Malformed);
                        }
                        notice(method.as_str().ok_or(Invalid::Malformed)?);
                    } else {
                        return Ok(Some(message));
                    }
                }
                self.line.clear();
            } else {
                // Allow a UTF-8 BOM and the "data: " prefix outside the payload.
                if self.line.len() >= self.max_message.saturating_add(9) {
                    return Err(Invalid::MessageLimit);
                }
                self.line.push(byte);
            }
        }
        Ok(None)
    }

    fn end_line(&mut self) -> Result<Option<Json>, Invalid> {
        let line = std::str::from_utf8(&self.line).map_err(|_| Invalid::Malformed)?;
        let line = if std::mem::take(&mut self.first) {
            line.trim_start_matches('\u{feff}')
        } else {
            line
        };
        if !line.is_empty() {
            let (field, value) = line.split_once(':').unwrap_or((line, ""));
            if field == "data" {
                let value = value.strip_prefix(' ').unwrap_or(value);
                if self.data.len().saturating_add(value.len()) > self.max_message {
                    return Err(Invalid::MessageLimit);
                }
                self.data.extend_from_slice(value.as_bytes());
                self.data.push(b'\n');
            }
            return Ok(None);
        }
        // A server may prime the stream with an empty data field.
        self.data.pop();
        if self.data.is_empty() {
            return Ok(None);
        }
        let message: Json = serde_json::from_slice(&self.data).map_err(|_| Invalid::Malformed)?;
        self.data.clear();
        if message.get("jsonrpc").and_then(Json::as_str) != Some("2.0") {
            return Err(Invalid::Malformed);
        }
        Ok(Some(message))
    }
}
