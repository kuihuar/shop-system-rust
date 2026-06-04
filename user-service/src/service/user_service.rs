use tonic::{Request, Response, Status};

use shop_proto::shop::base::BaseResp;

use crate::error::AppError;
use shop_proto::shop::user::{
    GetUserReq, GetUserResp, LoginReq, LoginResp, RegisterReq, RegisterResp, User,
    user_service_server::UserService,
};

use crate::repo::user_repo::UserRepo;

pub struct GrpcUserService {
    repo: UserRepo,
}

impl GrpcUserService {
    pub fn new(repo: UserRepo) -> Self {
        Self { repo }
    }
}

#[tonic::async_trait]
impl UserService for GrpcUserService {
    async fn register(
        &self,
        request: Request<RegisterReq>,
    ) -> Result<Response<RegisterResp>, Status> {
        shared::telemetry::run_grpc_server("Register", request, |request| async {
            let req = request.into_inner();

            if req.username.is_empty() || req.password.trim().is_empty() {
                return Ok(Response::new(RegisterResp {
                    base: Some(to_base(&AppError::InvalidParam)),
                    user_id: 0,
                    token: String::new(),
                }));
            }
            match self.repo.register(&req.username, &req.password).await {
                Ok((user_id, token)) => Ok(Response::new(RegisterResp {
                    base: Some(BaseResp {
                        code: 0,
                        message: "ok".to_string(),
                    }),
                    user_id,
                    token,
                })),
                Err(e) => Ok(Response::new(RegisterResp {
                    base: Some(to_base(&e)),
                    user_id: 0,
                    token: String::new(),
                })),
            }
        })
        .await
    }

    async fn login(&self, request: Request<LoginReq>) -> Result<Response<LoginResp>, Status> {
        shared::telemetry::run_grpc_server("Login", request, |request| async {
            let req = request.into_inner();
            if req.username.trim().is_empty() || req.password.trim().is_empty() {
                return Ok(Response::new(LoginResp {
                    base: Some(to_base(&AppError::InvalidParam)),
                    user_id: 0,
                    token: String::new(),
                }));
            }
            match self.repo.login(&req.username, &req.password).await {
                Ok((user_id, token)) => Ok(Response::new(LoginResp {
                    base: Some(BaseResp {
                        code: 0,
                        message: "ok".to_string(),
                    }),
                    user_id,
                    token,
                })),
                Err(e) => Ok(Response::new(LoginResp {
                    base: Some(to_base(&e)),
                    user_id: 0,
                    token: String::new(),
                })),
            }
        })
        .await
    }

    async fn get_user(
        &self,
        request: Request<GetUserReq>,
    ) -> Result<Response<GetUserResp>, Status> {
        shared::telemetry::run_grpc_server("GetUser", request, |request| async {
            let req = request.into_inner();
            if req.user_id <= 0 {
                return Ok(Response::new(GetUserResp {
                    base: Some(to_base(&AppError::InvalidParam)),
                    user: None,
                }));
            }
            match self.repo.get_user(req.user_id).await {
                Ok(u) => Ok(Response::new(GetUserResp {
                    base: Some(BaseResp {
                        code: 0,
                        message: "ok".to_string(),
                    }),
                    user: Some(User {
                        id: u.id,
                        username: u.username,
                        created_at: u.created_at,
                    }),
                })),
                Err(e) => Ok(Response::new(GetUserResp {
                    base: Some(to_base(&e)),
                    user: None,
                })),
            }
        })
        .await
    }
}

fn to_base(err: &AppError) -> BaseResp {
    let (code, message) = err.to_code_msg();
    BaseResp { code, message }
}
