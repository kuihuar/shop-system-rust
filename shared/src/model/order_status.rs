/// 订单状态枚举，对应 Go 版本的 model 包中的字符串常量
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderStatus {
    Created,
    StockReserved,
    Paying,
    Paid,
    Cancelled,
    Failed,
}

impl OrderStatus {
    /// 返回状态对应的字符串表示
    pub fn as_str(&self) -> &'static str {
        match self {
            OrderStatus::Created => "CREATED",
            OrderStatus::StockReserved => "STOCK_RESERVED",
            OrderStatus::Paying => "PAYING",
            OrderStatus::Paid => "PAID",
            OrderStatus::Cancelled => "CANCELLED",
            OrderStatus::Failed => "FAILED",
        }
    }

    /// 判断当前状态是否可以取消订单，与 Go 版本 CanCancel 逻辑一致
    pub fn can_cancel(&self) -> bool {
        matches!(
            self,
            OrderStatus::Created
                | OrderStatus::StockReserved
                | OrderStatus::Paying
                | OrderStatus::Paid
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_as_str() {
        assert_eq!(OrderStatus::Created.as_str(), "CREATED");
        assert_eq!(OrderStatus::Cancelled.as_str(), "CANCELLED");
    }

    #[test]
    fn test_can_cancel() {
        assert!(OrderStatus::Created.can_cancel());
        assert!(OrderStatus::Paid.can_cancel());
        assert!(!OrderStatus::Cancelled.can_cancel());
        assert!(!OrderStatus::Failed.can_cancel());
    }
}
