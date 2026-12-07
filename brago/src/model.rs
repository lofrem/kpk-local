use chrono::{DateTime, Local, Timelike};
use serde::{Deserialize, Serialize};

/// Одно зафиксированное нажатие кнопки «+1 ДА».
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Press {
    /// Порядковый номер нажатия внутри пары, начиная с 1.
    pub number: u32,
    /// Момент нажатия с точностью до секунды.
    pub at: DateTime<Local>,
    /// Сколько секунд прошло с начала пары.
    pub elapsed_secs: i64,
}

/// Одна ставка: кто и сколько слов «да» ожидает.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bet {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub expected_words: u32,
}

/// Завершённая пара: от первого нажатия до кнопки «Конец».
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairRecord {
    pub id: u64,
    /// Все ставки, сделанные на эту пару.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bets: Vec<Bet>,
    /// Старое поле одиночной ставки. Нужно только для чтения прежних JSON.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Старое поле одиночной ставки. Нужно только для чтения прежних JSON.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_words: Option<u32>,
    pub started_at: DateTime<Local>,
    pub ended_at: DateTime<Local>,
    pub duration_secs: i64,
    pub words: u32,
    pub presses: Vec<Press>,
}

impl PairRecord {
    /// Средний темп именно этой пары, слов в минуту.
    pub fn words_per_minute(&self) -> Option<f64> {
        (self.duration_secs > 0).then(|| self.words as f64 * 60.0 / self.duration_secs as f64)
    }
}

/// Пара, которая идёт прямо сейчас. В JSON попадает только после «Конец».
#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub started_at: DateTime<Local>,
    pub presses: Vec<Press>,
}

impl ActiveSession {
    pub fn new(started_at: DateTime<Local>) -> Self {
        Self {
            started_at,
            presses: Vec::new(),
        }
    }

    pub fn add_press(&mut self, at: DateTime<Local>) {
        let number = self.presses.len() as u32 + 1;
        let elapsed_secs = (at - self.started_at).num_seconds().max(0);
        self.presses.push(Press {
            number,
            at,
            elapsed_secs,
        });
    }

    pub fn words(&self) -> usize {
        self.presses.len()
    }

    pub fn finish(self, ended_at: DateTime<Local>, id: u64, bets: Vec<Bet>) -> PairRecord {
        let ended_at = ended_at.max(self.started_at);
        PairRecord {
            id,
            bets,
            name: String::new(),
            expected_words: None,
            started_at: self.started_at,
            ended_at,
            duration_secs: (ended_at - self.started_at).num_seconds().max(0),
            words: self.presses.len() as u32,
            presses: self.presses,
        }
    }
}

/// Вся сохранённая история пар.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct History {
    #[serde(default)]
    pub pairs: Vec<PairRecord>,
}

impl History {
    /// Переносит старую одиночную ставку (name + expected_words) в список ставок.
    pub fn migrate_legacy_bets(&mut self) {
        for pair in &mut self.pairs {
            if pair.bets.is_empty() {
                if let Some(expected_words) = pair.expected_words.take() {
                    pair.bets.push(Bet {
                        name: std::mem::take(&mut pair.name),
                        expected_words,
                    });
                } else {
                    pair.name.clear();
                }
            } else {
                pair.name.clear();
                pair.expected_words = None;
            }
        }
    }

    pub fn next_id(&self) -> u64 {
        self.pairs.iter().map(|pair| pair.id).max().unwrap_or(0) + 1
    }

    pub fn total_words(&self) -> u64 {
        self.pairs.iter().map(|pair| pair.words as u64).sum()
    }

    /// Среднее арифметическое числа слов на завершённую пару.
    pub fn average_words(&self) -> Option<f64> {
        (!self.pairs.is_empty()).then(|| self.total_words() as f64 / self.pairs.len() as f64)
    }

    /// Средняя продолжительность завершённой пары в секундах.
    pub fn average_duration_secs(&self) -> Option<f64> {
        (!self.pairs.is_empty()).then(|| {
            let total: i64 = self
                .pairs
                .iter()
                .map(|pair| pair.duration_secs.max(0))
                .sum();
            total as f64 / self.pairs.len() as f64
        })
    }

    /// Общее число слов, делённое на общее время всех пар.
    pub fn average_words_per_minute(&self) -> Option<f64> {
        let total_secs: i64 = self
            .pairs
            .iter()
            .map(|pair| pair.duration_secs.max(0))
            .sum();
        (total_secs > 0).then(|| self.total_words() as f64 * 60.0 / total_secs as f64)
    }
}

/// Текущее локальное время, усечённое до секунды.
pub fn now_seconds() -> DateTime<Local> {
    let now = Local::now();
    now.with_nanosecond(0).unwrap_or(now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(minute: u32, second: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 12, 7, 10, minute, second)
            .single()
            .expect("корректная локальная дата")
    }

    fn pair(id: u64, words: u32, duration_secs: i64) -> PairRecord {
        PairRecord {
            id,
            bets: Vec::new(),
            name: String::new(),
            expected_words: None,
            started_at: at(0, 0),
            ended_at: at(0, 0) + chrono::Duration::seconds(duration_secs),
            duration_secs,
            words,
            presses: (1..=words)
                .map(|number| Press {
                    number,
                    at: at(0, 0),
                    elapsed_secs: 0,
                })
                .collect(),
        }
    }

    #[test]
    fn active_session_collects_presses_and_elapsed_time() {
        let mut session = ActiveSession::new(at(0, 0));
        session.add_press(at(0, 5));
        session.add_press(at(1, 15));

        assert_eq!(session.words(), 2);
        assert_eq!(session.presses[0].number, 1);
        assert_eq!(session.presses[1].number, 2);
        assert_eq!(session.presses[1].elapsed_secs, 75);

        let finished = session.finish(
            at(2, 0),
            7,
            vec![
                Bet {
                    name: "Иван".to_owned(),
                    expected_words: 15,
                },
                Bet {
                    name: "Пётр".to_owned(),
                    expected_words: 20,
                },
            ],
        );

        assert_eq!(finished.id, 7);
        assert_eq!(finished.bets.len(), 2);
        assert_eq!(finished.bets[0].name, "Иван");
        assert_eq!(finished.bets[1].expected_words, 20);
        assert_eq!(finished.words, 2);
        assert_eq!(finished.duration_secs, 120);
        assert_eq!(finished.presses[1].elapsed_secs, 75);
    }

    #[test]
    fn arithmetic_mean_is_calculated_over_completed_pairs() {
        let mut history = History::default();
        assert_eq!(history.average_words(), None);

        history.pairs.push(pair(1, 10, 60));
        history.pairs.push(pair(2, 20, 120));

        assert_eq!(history.total_words(), 30);
        assert!((history.average_words().unwrap() - 15.0).abs() < f64::EPSILON);
        assert!((history.average_duration_secs().unwrap() - 90.0).abs() < f64::EPSILON);
        assert!((history.average_words_per_minute().unwrap() - 10.0).abs() < f64::EPSILON);
        assert_eq!(history.next_id(), 3);
    }

    #[test]
    fn zero_duration_pair_has_no_rate() {
        let pair = pair(1, 3, 0);
        assert_eq!(pair.words_per_minute(), None);
    }

    #[test]
    fn legacy_single_bet_is_migrated_to_bets_list() {
        let json = r#"{
            "pairs": [{
                "id": 1,
                "name": "Иван",
                "expected_words": 4,
                "started_at": "2026-12-07T10:00:00+03:00",
                "ended_at": "2026-12-07T10:01:00+03:00",
                "duration_secs": 60,
                "words": 1,
                "presses": []
            }]
        }"#;

        let mut history: History = serde_json::from_str(json).expect("старый JSON должен читаться");
        history.migrate_legacy_bets();

        assert_eq!(
            history.pairs[0].bets,
            vec![Bet {
                name: "Иван".to_owned(),
                expected_words: 4,
            }]
        );
        assert_eq!(history.pairs[0].name, "");
        assert_eq!(history.pairs[0].expected_words, None);
    }

    #[test]
    fn history_without_bets_still_loads() {
        let json = r#"{
            "pairs": [{
                "id": 1,
                "started_at": "2026-12-07T10:00:00+03:00",
                "ended_at": "2026-12-07T10:01:00+03:00",
                "duration_secs": 60,
                "words": 1,
                "presses": []
            }]
        }"#;

        let history: History = serde_json::from_str(json).expect("старый JSON должен читаться");
        assert!(history.pairs[0].bets.is_empty());
    }
}
