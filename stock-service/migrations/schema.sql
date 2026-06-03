CREATE TABLE IF NOT EXISTS skus (
    sku_id       TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    total_qty    INTEGER NOT NULL,
    reserved_qty INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS reservations (
    order_id TEXT NOT NULL,
    sku_id   TEXT NOT NULL,
    qty      INTEGER NOT NULL,
    status   TEXT NOT NULL,
    PRIMARY KEY (order_id, sku_id),
    FOREIGN KEY (sku_id) REFERENCES skus(sku_id)
);

INSERT OR IGNORE INTO skus (sku_id, name, total_qty, reserved_qty)
VALUES ('SKU001', 'Widget A', 100, 0);

INSERT OR IGNORE INTO skus (sku_id, name, total_qty, reserved_qty)
VALUES ('SKU002', 'Widget B', 50, 0);
