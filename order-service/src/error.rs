use shared::errno;

#[derive(Debug)]
pub enum AppError {
    InvalidParam,
    NotFound,
    Conflict,
    Insufficient,
    Internal(String),
}

impl AppError {
    pub fn to_code_msg(&self) -> (i32, String) {
        match self {
            AppError::InvalidParam => (
                errno::ERR_INVALID_PARAM,
                errno::message(errno::ERR_INVALID_PARAM).to_string(),
            ),
            AppError::NotFound => (
                errno::ERR_NOT_FOUND,
                errno::message(errno::ERR_NOT_FOUND).to_string(),
            ),
            AppError::Conflict => (
                errno::ERR_CONFLICT,
                errno::message(errno::ERR_CONFLICT).to_string(),
            ),
            AppError::Insufficient => (
                errno::ERR_INSUFFICIENT,
                errno::message(errno::ERR_INSUFFICIENT).to_string(),
            ),
            AppError::Internal(msg) => (errno::ERR_INTERNAL, msg.clone()),
        }
    }
}
