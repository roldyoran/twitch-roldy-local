//! Cuenta atrás: lógica pura de tiempo (sin GPUI ni reloj real).
//!
//! La vista solo muestra lo que calculan estas funciones; los tests fijan
//! el formato `MM:SS` / `H:MM:SS` y el redondeo hacia arriba, igual que la
//! web (el último segundo se ve entero hasta llegar a cero).

pub mod view;

pub use view::CountdownOverlayView;
pub use view::box_view;

/// Segundos restantes hasta `deadline_ms` vistos desde `now_ms`, con
/// redondeo hacia arriba: a falta de 0,2 s todavía queda 1.
pub fn remaining_secs(deadline_ms: i64, now_ms: i64) -> u64 {
    let diff = deadline_ms.saturating_sub(now_ms);
    if diff <= 0 {
        0
    } else {
        ((diff + 999) / 1000) as u64
    }
}

/// Formatea como la web: `MM:SS` y, desde una hora, `H:MM:SS`.
pub fn format_clock(total_secs: u64) -> String {
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = total_secs / 3600;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Temporizador con deadline absoluto en milisegundos Unix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountdownTimer {
    deadline_ms: i64,
}

impl CountdownTimer {
    /// Empieza ahora y termina dentro de `minutes` minutos.
    pub fn start(now_ms: i64, minutes: u32) -> Self {
        Self {
            deadline_ms: now_ms.saturating_add(i64::from(minutes) * 60_000),
        }
    }

    pub fn remaining_secs(&self, now_ms: i64) -> u64 {
        remaining_secs(self.deadline_ms, now_ms)
    }

    pub fn is_finished(&self, now_ms: i64) -> bool {
        now_ms >= self.deadline_ms
    }

    pub fn deadline_ms(&self) -> i64 {
        self.deadline_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formato_como_la_web() {
        assert_eq!(format_clock(0), "00:00");
        assert_eq!(format_clock(9), "00:09");
        assert_eq!(format_clock(59), "00:59");
        assert_eq!(format_clock(60), "01:00");
        assert_eq!(format_clock(600), "10:00");
        assert_eq!(format_clock(3599), "59:59");
        assert_eq!(format_clock(3600), "1:00:00");
        assert_eq!(format_clock(3661), "1:01:01");
        assert_eq!(format_clock(10_800), "3:00:00");
    }

    #[test]
    fn redondea_hacia_arriba_y_satura() {
        assert_eq!(remaining_secs(10_000, 0), 10);
        assert_eq!(remaining_secs(10_000, 1), 10);
        assert_eq!(remaining_secs(10_000, 9_001), 1);
        assert_eq!(remaining_secs(10_000, 9_999), 1);
        assert_eq!(remaining_secs(10_000, 10_000), 0);
        assert_eq!(remaining_secs(10_000, 20_000), 0);
        assert_eq!(remaining_secs(0, 5_000), 0);
    }

    #[test]
    fn temporizador_arranca_y_termina() {
        let timer = CountdownTimer::start(1_000, 10);
        assert_eq!(timer.deadline_ms(), 601_000);
        assert_eq!(timer.remaining_secs(1_000), 600);
        assert_eq!(timer.remaining_secs(301_000), 300);
        assert!(!timer.is_finished(600_999));
        assert!(timer.is_finished(601_000));
        assert_eq!(timer.remaining_secs(601_000), 0);
    }
}
