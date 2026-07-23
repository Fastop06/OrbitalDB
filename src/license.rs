/// Полный функционал доступен всем — никаких ограничений LITE/PRO.
pub fn is_pro() -> bool {
    true
}

/// Больше не используется, сохранено для обратной совместимости тестов.
pub fn _test_set_pro_mode(_val: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_pro_always_true() {
        assert!(is_pro());
    }
}
