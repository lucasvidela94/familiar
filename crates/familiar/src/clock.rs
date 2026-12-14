#[allow(
    clippy::disallowed_methods,
    reason = "borde de reloj del binario; core recibe now_ms como dato"
)]
#[must_use]
pub fn now_ms() -> u64 {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}
