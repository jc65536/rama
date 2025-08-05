// Roto function to service

use rama::{Context, Service};
use rama_http::{Body, Request, Response};
use roto;
use std::{convert::Infallible, path::Path};

#[derive(Clone)]
struct CloneResponse {
    member: u32
}

// Request with no body
type CloneRequest = Request<()>;

pub struct RotoScript {
    program: roto::Compiled,
}

pub struct RotoService {
    func: roto::TypedFunc<
        (),
        (roto::Val<CloneRequest>,),
        roto::Verdict<roto::Val<CloneResponse>, ()>,
    >,
}

impl Service<(), Request> for RotoService {
    type Response = Response;

    type Error = Infallible;

    async fn serve(&self, _ctx: Context<()>, req: Request) -> Result<Self::Response, Self::Error> {
        let (parts, _) = req.into_parts();
        let req = CloneRequest::from_parts(parts, ());
        match self.func.call(&mut (), roto::Val(req)) {
            roto::Verdict::Accept(roto::Val(res)) => {
                Ok(Response::default())
            }
            roto::Verdict::Reject(_) => panic!("Roto reject"),
        }
    }
}

impl RotoScript {
    pub fn new(script_path: &Path) -> RotoScript {
        // Create a runtime
        let mut runtime = roto::Runtime::new();

        runtime
            .register_clone_type_with_name::<CloneRequest>("Request", "HTTP request")
            .unwrap();

        runtime
            .register_clone_type_with_name::<CloneResponse>("Response", "HTTP response")
            .unwrap();

        let program = roto::FileTree::read(script_path).compile(runtime).unwrap();

        RotoScript { program }
    }

    pub fn get_service(&mut self, name: &str) -> RotoService {
        let func = self
            .program
            .get_function::<(), (roto::Val<CloneRequest>,), roto::Verdict<roto::Val<CloneResponse>, ()>>(name)
            .unwrap();
        RotoService { func }
    }
}
