pub mod shop {
    pub mod base {
        include!("gen/shop.base.rs");
    }

    pub mod user {
        include!("gen/shop.user.rs");
    }

    pub mod stock {
        include!("gen/shop.stock.rs");
    }

    pub mod order {
        include!("gen/shop.order.rs");
    }
}
