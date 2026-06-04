use tonic::{Request, Response, Status};

use shop_proto::shop::base::BaseResp;

use crate::error::AppError;
use crate::repo::stock_repo::StockRepo;
use shop_proto::shop::stock::{
    GetStockReq, GetStockResp, ReleaseStockReq, ReleaseStockResp, ReserveStockReq,
    ReserveStockResp, SkuStock, stock_service_server::StockService,
};

pub struct GrpcStockService {
    repo: StockRepo,
}

impl GrpcStockService {
    pub fn new(repo: StockRepo) -> Self {
        Self { repo }
    }
}

#[tonic::async_trait]
impl StockService for GrpcStockService {
    async fn get_stock(
        &self,
        request: Request<GetStockReq>,
    ) -> Result<Response<GetStockResp>, Status> {
        shared::telemetry::run_grpc_server("GetStock", request, |request| async {
            let req = request.into_inner();

            if req.sku_id.trim().is_empty() {
                return Ok(Response::new(GetStockResp {
                    base: Some(to_base(&AppError::InvalidParam)),
                    stock: None,
                }));
            }

            match self.repo.get_stock(&req.sku_id).await {
                Ok(s) => Ok(Response::new(GetStockResp {
                    base: Some(ok_base()),
                    stock: Some(SkuStock {
                        sku_id: s.sku_id,
                        name: s.name,
                        total_qty: s.total_qty,
                        available_qty: s.total_qty - s.reserved_qty,
                    }),
                })),
                Err(e) => Ok(Response::new(GetStockResp {
                    base: Some(to_base(&e)),
                    stock: None,
                })),
            }
        })
        .await
    }

    async fn reserve_stock(
        &self,
        request: Request<ReserveStockReq>,
    ) -> Result<Response<ReserveStockResp>, Status> {
        shared::telemetry::run_grpc_server("ReserveStock", request, |request| async {
            let req = request.into_inner();

            match self
                .repo
                .reserve_stock(&req.sku_id, req.qty, &req.order_id)
                .await
            {
                Ok(()) => Ok(Response::new(ReserveStockResp {
                    base: Some(ok_base()),
                })),
                Err(e) => Ok(Response::new(ReserveStockResp {
                    base: Some(to_base(&e)),
                })),
            }
        })
        .await
    }

    async fn release_stock(
        &self,
        request: Request<ReleaseStockReq>,
    ) -> Result<Response<ReleaseStockResp>, Status> {
        shared::telemetry::run_grpc_server("ReleaseStock", request, |request| async {
            let req = request.into_inner();

            match self
                .repo
                .release_stock(&req.sku_id, &req.order_id, req.qty)
                .await
            {
                Ok(()) => Ok(Response::new(ReleaseStockResp {
                    base: Some(ok_base()),
                })),
                Err(e) => Ok(Response::new(ReleaseStockResp {
                    base: Some(to_base(&e)),
                })),
            }
        })
        .await
    }
}

fn ok_base() -> BaseResp {
    BaseResp {
        code: shared::errno::OK,
        message: shared::errno::message(shared::errno::OK).to_string(),
    }
}

fn to_base(err: &AppError) -> BaseResp {
    let (code, message) = err.to_code_msg();
    BaseResp { code, message }
}
