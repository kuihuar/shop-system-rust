fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=idl/base.proto");
    println!("cargo:rerun-if-changed=idl/user.proto");
    println!("cargo:rerun-if-changed=idl/stock.proto");
    println!("cargo:rerun-if-changed=idl/order.proto");

    tonic_build::configure()
        .build_client(true)
        .build_server(true)
        .out_dir("src/gen")
        .compile_protos(
            &[
                "idl/base.proto",
                "idl/user.proto",
                "idl/stock.proto",
                "idl/order.proto",
            ],
            &["idl"],
        )?;

    Ok(())
}
