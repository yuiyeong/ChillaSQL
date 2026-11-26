//! 창 전체의 확대 단계. View menu의 Zoom In, Zoom Out, Actual Size가 바꾼다.

/// 확대 단계. 0이 1배이고 한 단계마다 1.2배다(VS Code의 `window.zoomLevel`과 같다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ZoomLevel(i8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomChange {
    In,
    Out,
    Reset,
}

impl ZoomLevel {
    /// 0.58배.
    pub const MIN: i8 = -3;
    /// 2.49배. 기본 창(1512px)이 607px 폭이 되어 더 키우면 쓸 수 없다.
    pub const MAX: i8 = 5;

    /// 끝 단계에서는 그대로다.
    pub fn apply(self, change: ZoomChange) -> ZoomLevel {
        match change {
            ZoomChange::In => ZoomLevel((self.0 + 1).min(Self::MAX)),
            ZoomChange::Out => ZoomLevel((self.0 - 1).max(Self::MIN)),
            ZoomChange::Reset => ZoomLevel::default(),
        }
    }

    /// webview에 줄 배율.
    pub fn factor(self) -> f64 {
        1.2_f64.powi(self.0.into())
    }

    /// 저장소의 값. 범위 밖이면 가까운 끝으로 자른다.
    pub fn from_stored(value: i64) -> ZoomLevel {
        ZoomLevel(value.clamp(Self::MIN.into(), Self::MAX.into()) as i8)
    }

    pub fn value(self) -> i64 {
        self.0.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(value: i64) -> ZoomLevel {
        ZoomLevel::from_stored(value)
    }

    #[test]
    fn apply_steps_one_level() {
        assert_eq!(ZoomLevel::default().apply(ZoomChange::In).value(), 1);
        assert_eq!(ZoomLevel::default().apply(ZoomChange::Out).value(), -1);
        assert_eq!(level(4).apply(ZoomChange::Reset), ZoomLevel::default());
    }

    #[test]
    fn apply_stops_at_the_ends() {
        assert_eq!(level(5).apply(ZoomChange::In).value(), 5);
        assert_eq!(level(-3).apply(ZoomChange::Out).value(), -3);
    }

    #[test]
    fn factor_is_1_2_per_level() {
        for (value, factor) in [(0, 1.0), (1, 1.2), (-1, 1.0 / 1.2), (2, 1.44)] {
            assert!((level(value).factor() - factor).abs() < 1e-9, "{value}");
        }
    }

    #[test]
    fn from_stored_clamps() {
        assert_eq!(level(100).value(), 5);
        assert_eq!(level(-100).value(), -3);
        assert_eq!(level(i64::MIN).value(), -3);
        assert_eq!(level(i64::MAX).value(), 5);
    }
}
