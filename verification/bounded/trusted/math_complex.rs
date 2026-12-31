use super::*;

#[kani::proof]
fn check_project80() {
    let (x, xe, y, ye) = kani::any();
    let r = project80(x, xe, y, ye);
    ensures!(project80);
}

#[kani::proof]
fn check_project32() {
    let (x, y) = kani::any();
    let r = project32(x, y);
    ensures!(project32);
}

#[kani::proof]
fn check_project64() {
    let (x, y) = kani::any();
    let r = project64(x, y);
    ensures!(project64);
}

#[kani::proof]
fn check_flip32() {
    let x = kani::any();
    let r = flip32(x);
    ensures!(flip32);
}

#[kani::proof]
fn check_flip64() {
    let x = kani::any();
    let r = flip64(x);
    ensures!(flip64);
}
