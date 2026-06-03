// 错误码常量，与 Go 版本的 errno 包保持一致
pub const OK: i32 = 0;
pub const ERR_INTERNAL: i32 = 10001;
pub const ERR_INVALID_PARAM: i32 = 10002;
pub const ERR_NOT_FOUND: i32 = 10003;
pub const ERR_UNAUTHORIZED: i32 = 10004;
pub const ERR_CONFLICT: i32 = 10005;
pub const ERR_INSUFFICIENT: i32 = 10006;

/// 根据错误码返回对应的消息
pub fn message(code: i32) -> &'static str {
    match code {
        OK => "ok",
        ERR_INTERNAL => "internal error",
        ERR_INVALID_PARAM => "invalid parameter",
        ERR_NOT_FOUND => "not found",
        ERR_UNAUTHORIZED => "unauthorized",
        ERR_CONFLICT => "conflict",
        ERR_INSUFFICIENT => "insufficient stock",
        _ => "unknown error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message() {
        assert_eq!(message(OK), "ok");
        assert_eq!(message(ERR_INTERNAL), "internal error");
        assert_eq!(message(99999), "unknown error");
    }
}
