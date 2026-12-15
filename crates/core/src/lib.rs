/// Returns the engine crate identifier.
pub const fn crate_name() -> &'static str {
    "core"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identifier_is_stable() {
        assert_eq!(crate_name(), "core");
    }
}
