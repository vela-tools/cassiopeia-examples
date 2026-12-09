use derive_more::Display;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// What a publisher's server is doing that makes an example fail, in one line.
///
/// It is printed in the run's log and lands in a table row of the tracking issue, which a line
/// break would end, so a reason is one line of text. Nothing parses it.
#[derive(Debug, Clone, PartialEq, Eq, Display, Deserialize, Serialize)]
#[serde(try_from = "String")]
pub struct OutageReason(String);

impl TryFrom<String> for OutageReason {
    type Error = OutageReasonError;

    fn try_from(value: String) -> Result<OutageReason, OutageReasonError> {
        if value.trim().is_empty() {
            Err(OutageReasonError::Empty)
        } else if value.contains(['\n', '\r']) {
            Err(OutageReasonError::SeveralLines)
        } else {
            Ok(OutageReason(value))
        }
    }
}

/// Why a declared outage's reason could not be read.
#[derive(Debug, Error)]
pub enum OutageReasonError {
    /// An outage has to say what the server does.
    #[error("a known outage's reason cannot be blank")]
    Empty,

    /// The reason spans more than one line.
    #[error("a known outage's reason has to fit on one line")]
    SeveralLines,
}

#[cfg(test)]
mod tests {
    use crate::outage_reason::{OutageReason, OutageReasonError};

    #[test]
    fn a_line_of_text_is_accepted() {
        let reason = OutageReason::try_from("the server answers 503 to every request".to_owned());

        assert_eq!(
            reason.map(|reason| reason.to_string()).ok(),
            Some("the server answers 503 to every request".to_owned())
        );
    }

    #[test]
    fn a_blank_reason_is_rejected() {
        assert!(matches!(OutageReason::try_from("  ".to_owned()), Err(OutageReasonError::Empty)));
    }

    #[test]
    fn a_reason_over_two_lines_is_rejected() {
        assert!(matches!(
            OutageReason::try_from("the server is down\nsince Monday".to_owned()),
            Err(OutageReasonError::SeveralLines)
        ));
    }

    #[test]
    fn a_reason_is_encoded_as_its_text() {
        let encoded = OutageReason::try_from("down".to_owned())
            .ok()
            .and_then(|reason| serde_json::to_string(&reason).ok());

        assert_eq!(encoded, Some("\"down\"".to_owned()));
    }
}
