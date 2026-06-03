use shared::errno;

#[derive(Debug)]
pub enum AppError {
    InvalidParam,
    Conflict,
    Unauthorized,
    NotFound,
    Internal(String),
}

impl AppError {
    /// 将错误映射为 (code, message)，使用 shared::errno 定义的统一错误码
    pub fn to_code_msg(&self) -> (i32, String) {
        match self {
            AppError::InvalidParam => (
                errno::ERR_INVALID_PARAM,
                errno::message(errno::ERR_INVALID_PARAM).to_string(),
            ),
            AppError::Conflict => (
                errno::ERR_CONFLICT,
                errno::message(errno::ERR_CONFLICT).to_string(),
            ),
            AppError::Unauthorized => (
                errno::ERR_UNAUTHORIZED,
                errno::message(errno::ERR_UNAUTHORIZED).to_string(),
            ),
            AppError::NotFound => (
                errno::ERR_NOT_FOUND,
                errno::message(errno::ERR_NOT_FOUND).to_string(),
            ),
            AppError::Internal(msg) => (errno::ERR_INTERNAL, msg.clone()),
        }
    }
}
