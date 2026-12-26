//! Stable identities and admission shared by ordinary shots, event Patterns
//! and repeating mounts. Nothing here depends on frame order or live slot IDs.
pub(super) fn birth(seed: u64, t: u32) -> u64 {
    seed ^ u64::from(t).wrapping_mul(0xd6e8feb86659fd93)
}
pub(super) fn member(batch: u64, k: usize) -> u64 {
    batch ^ (k as u64 + 1).wrapping_mul(0x94d049bb133111eb)
}
/// First unsatisfied tick. A caller reserves all ticks or none, including
/// silent source frames. The capacity function returns None past the clip.
pub(super) fn first_short(
    need: impl Iterator<Item = usize>,
    mut capacity: impl FnMut(usize) -> Option<usize>,
) -> Option<usize> {
    need.enumerate()
        .position(|(i, n)| capacity(i).is_none_or(|c| c < n))
}
