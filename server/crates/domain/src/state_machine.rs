use super::media::AvailabilityState;

/// Combined signals used to compute a title's reconciled availability state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AvailabilitySignals {
    pub in_jellyfin: bool,
    pub arr_has_file: bool,
    pub in_queue: bool,
    pub disk_exists: Option<bool>,
}

/// Evaluates the canonical `AvailabilityState` according to precedence rules:
/// missing-on-disk overrides stale Jellyfin/*arr flags, active Jellyfin playback
/// takes priority over upgrade queues, and *arr files absent from Jellyfin become
/// `PendingImport`.
pub fn resolve_availability(signals: AvailabilitySignals) -> AvailabilityState {
    if (signals.in_jellyfin || signals.arr_has_file) && signals.disk_exists == Some(false) {
        return AvailabilityState::MissingOnDisk;
    }

    if signals.in_jellyfin {
        return AvailabilityState::Available;
    }

    if signals.in_queue {
        return AvailabilityState::Downloading;
    }

    if signals.arr_has_file {
        return AvailabilityState::PendingImport;
    }

    AvailabilityState::NotRequested
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_on_disk_overrides_jellyfin_and_arr() {
        assert_eq!(
            resolve_availability(AvailabilitySignals {
                in_jellyfin: true,
                arr_has_file: true,
                in_queue: false,
                disk_exists: Some(false),
            }),
            AvailabilityState::MissingOnDisk
        );

        assert_eq!(
            resolve_availability(AvailabilitySignals {
                in_jellyfin: false,
                arr_has_file: true,
                in_queue: true,
                disk_exists: Some(false),
            }),
            AvailabilityState::MissingOnDisk
        );
    }

    #[test]
    fn available_takes_priority_over_upgrade_queue() {
        assert_eq!(
            resolve_availability(AvailabilitySignals {
                in_jellyfin: true,
                arr_has_file: true,
                in_queue: true,
                disk_exists: Some(true),
            }),
            AvailabilityState::Available
        );
    }

    #[test]
    fn unchecked_disk_still_allows_available_and_pending_import() {
        assert_eq!(
            resolve_availability(AvailabilitySignals {
                in_jellyfin: true,
                arr_has_file: false,
                in_queue: false,
                disk_exists: None,
            }),
            AvailabilityState::Available
        );

        assert_eq!(
            resolve_availability(AvailabilitySignals {
                in_jellyfin: false,
                arr_has_file: true,
                in_queue: false,
                disk_exists: None,
            }),
            AvailabilityState::PendingImport
        );
    }

    #[test]
    fn downloading_and_not_requested_states() {
        assert_eq!(
            resolve_availability(AvailabilitySignals {
                in_jellyfin: false,
                arr_has_file: false,
                in_queue: true,
                disk_exists: None,
            }),
            AvailabilityState::Downloading
        );

        assert_eq!(
            resolve_availability(AvailabilitySignals {
                in_jellyfin: false,
                arr_has_file: false,
                in_queue: false,
                disk_exists: None,
            }),
            AvailabilityState::NotRequested
        );
    }
}
