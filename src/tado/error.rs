use reqwest::{Error as HttpError, StatusCode, Url};

/// Authentication Errors.
#[derive(Debug)]
pub enum AuthError {
    /// Authentication failed because of an HTTP client error.
    Http(HttpError),

    /// The device authentication flow took too long to complete.
    Timeout,

    /// Unexpected status from the Auth API.
    UnexpectedStatus(StatusCode, Url),

    /// Token file persistence error.
    Io(std::io::Error),
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::Http(inner) => std::fmt::Display::fmt(inner, f),
            AuthError::Timeout => write!(f, "device auth flow took too long to complete"),
            AuthError::UnexpectedStatus(status, url) => {
                write!(f, "unexpected auth API status {} for URL {}", status, url)
            }
            AuthError::Io(inner) => write!(f, "token file I/O error: {}", inner),
        }
    }
}

impl std::error::Error for AuthError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AuthError::Http(ref inner) => Some(inner),
            AuthError::Io(ref inner) => Some(inner),
            AuthError::Timeout => None,
            AuthError::UnexpectedStatus(_, _) => None,
        }
    }
}

impl From<HttpError> for AuthError {
    fn from(value: HttpError) -> Self {
        AuthError::Http(value)
    }
}

impl From<std::io::Error> for AuthError {
    fn from(value: std::io::Error) -> Self {
        AuthError::Io(value)
    }
}
