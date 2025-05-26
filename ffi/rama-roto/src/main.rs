use roto::{FileTree, Runtime, Val, Verdict, roto_method};
use std::net::IpAddr;
use std::path::Path;

#[derive(Clone, Copy)]
struct AddrRange {
    min: IpAddr,
    max: IpAddr,
}

fn run_script(path: &Path) {
    // Create a runtime
    let mut runtime = Runtime::new();

    // Register the AddrRange type into the runtime with a docstring
    runtime
        .register_clone_type::<AddrRange>("A range of IP addresses")
        .unwrap();

    // Register the contains method on AddrRange
    #[roto_method(runtime, AddrRange)]
    fn contains(range: &AddrRange, addr: &IpAddr) -> bool {
        range.min <= *addr && *addr <= range.max
    }

    // Compile the program
    let mut program = FileTree::read(path).compile(runtime).unwrap();

    // Extract the Roto filtermap, which is accessed as a function
    let function = program
        .get_function::<(), (Val<AddrRange>, IpAddr), Verdict<IpAddr, ()>>("within_range")
        .unwrap();

    // Run the filtermap
    let range = AddrRange {
        min: "10.10.10.10".parse().unwrap(),
        max: "10.10.10.12".parse().unwrap(),
    };

    let in_range = "10.10.10.11".parse().unwrap();
    println!("{:?}", function.call(&mut (), roto::Val(range), in_range));

    let out_of_range = "10.10.11.10".parse().unwrap();
    println!(
        "{:?}",
        function.call(&mut (), roto::Val(range), out_of_range)
    );
}

fn main() {
    run_script(Path::new("src-roto/example.roto"));
}
