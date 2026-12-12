//! Reads an event stream, the `text/event-stream` form a Streamable HTTP
//! server may answer a request with, as the HTML standard defines it: lines
//! ended by a line feed, a carriage return, or both; a blank line ends an
//! event; `data` lines join with a line feed; `event` names its type; a line
//! that starts with a colon is a comment. `id` and `retry` are read and
//! dropped: the pack never resumes a stream (decision 0533).
//!
//! It holds no limit of its own; its caller counts the bytes it is given,
//! and what it holds of an event not yet ended.

/// One event the stream dispatched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Event {
    /// Its type, when an `event` line named one.
    pub kind: Option<String>,
    /// Its data, its lines joined with a line feed.
    pub data: String,
}

/// Bytes that are not text: nothing after them can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NotText;

/// An event stream read as its bytes arrive.
#[derive(Debug, Default)]
pub(crate) struct Reader {
    /// Bytes of a line that has not ended yet.
    pending: Vec<u8>,
    /// Whether the last byte taken was a carriage return, so that a line
    /// feed right after it ends no second line.
    after_cr: bool,
    /// Whether the start of the stream, where a byte-order mark may stand,
    /// is behind.
    started: bool,
    data: Option<String>,
    kind: Option<String>,
}

const BOM: &[u8] = b"\xEF\xBB\xBF";

impl Reader {
    /// The bytes it holds of a line and an event that have not ended yet,
    /// so that its caller can bound one message before it ends.
    pub(crate) fn held(&self) -> usize {
        self.pending
            .len()
            .saturating_add(self.data.as_ref().map_or(0, String::len))
    }

    /// Takes the next bytes and gives the events they complete, in order.
    pub(crate) fn push(&mut self, mut bytes: &[u8]) -> Result<Vec<Event>, NotText> {
        let mut events = Vec::new();
        if !self.started {
            // The mark may be split across the first chunks: wait for it.
            let seen = self.pending.len() + bytes.len();
            if seen < BOM.len() && BOM.starts_with(&[self.pending.as_slice(), bytes].concat()) {
                self.pending.extend_from_slice(bytes);
                return Ok(events);
            }
            let mut head = std::mem::take(&mut self.pending);
            head.extend_from_slice(bytes);
            self.started = true;
            let rest = head.strip_prefix(BOM).unwrap_or(&head).to_vec();
            return self.push(&rest);
        }
        while let Some(&byte) = bytes.first() {
            bytes = &bytes[1..];
            let after_cr = std::mem::replace(&mut self.after_cr, byte == b'\r');
            match byte {
                b'\n' if after_cr => {}
                b'\n' | b'\r' => {
                    let line = std::mem::take(&mut self.pending);
                    if let Some(event) = self.line(&line)? {
                        events.push(event);
                    }
                }
                _ => self.pending.push(byte),
            }
        }
        Ok(events)
    }

    /// Reads one whole line. A blank line ends the event being built.
    fn line(&mut self, line: &[u8]) -> Result<Option<Event>, NotText> {
        let line = std::str::from_utf8(line).map_err(|_| NotText)?;
        if line.is_empty() {
            let kind = self.kind.take();
            return Ok(self.data.take().map(|data| Event { kind, data }));
        }
        if line.starts_with(':') {
            return Ok(None);
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "data" => match self.data.as_mut() {
                Some(data) => {
                    data.push('\n');
                    data.push_str(value);
                }
                None => self.data = Some(value.to_owned()),
            },
            "event" => self.kind = Some(value.to_owned()).filter(|kind| !kind.is_empty()),
            // `id` and `retry` serve a resumption the pack never makes; any
            // other field is ignored, as the standard says.
            _ => {}
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use super::*;

    fn all(chunks: &[&[u8]]) -> Vec<Event> {
        let mut reader = Reader::default();
        chunks
            .iter()
            .flat_map(|chunk| reader.push(chunk).unwrap())
            .collect()
    }

    fn data(event: &Event) -> &str {
        &event.data
    }

    #[test]
    fn events_are_read_whatever_ends_their_lines_and_wherever_the_chunks_split() {
        let text: &[u8] = b"\xEF\xBB\xBFid: 0\ndata:\n\n: a comment\n\nevent: message\r\ndata: {\"a\":1}\r\n\r\ndata: one\rdata:two\r\r";
        let whole = all(&[text]);
        assert_eq!(whole.len(), 3);
        assert_eq!(data(&whole[0]), "");
        assert_eq!(whole[1].kind.as_deref(), Some("message"));
        assert_eq!(data(&whole[1]), "{\"a\":1}");
        assert_eq!(whole[2].kind, None);
        assert_eq!(data(&whole[2]), "one\ntwo");
        // Split at every byte: the same events, a carriage return and its
        // line feed in different chunks included.
        let bytes: Vec<&[u8]> = text.chunks(1).collect();
        assert_eq!(all(&bytes), whole);
    }

    #[test]
    fn an_event_not_ended_by_a_blank_line_is_not_given() {
        assert!(all(&[b"data: {\"a\":1}\n"]).is_empty());
        assert!(all(&[b"event: message\n\n"]).is_empty());
    }

    #[test]
    fn bytes_that_are_not_text_stop_the_reader() {
        let mut reader = Reader::default();
        assert_eq!(reader.push(b"data: \xFF\xFE\n"), Err(NotText));
    }
}
