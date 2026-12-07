use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Local};
use eframe::egui::{self, Align, Color32, Layout, RichText};

use crate::model::{ActiveSession, History, PairRecord, Press, now_seconds};
use crate::storage;

const ACCENT: Color32 = Color32::from_rgb(96, 214, 164);
const ACCENT_DARK: Color32 = Color32::from_rgb(13, 30, 23);
const MUTED: Color32 = Color32::from_rgb(148, 158, 170);
const DANGER: Color32 = Color32::from_rgb(236, 130, 130);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Number,
    Journal,
    History,
}

pub struct CounterApp {
    tab: Tab,
    history: History,
    active: Option<ActiveSession>,
    last_finished: Option<PairRecord>,
    history_path: PathBuf,
    load_error: Option<String>,
    save_error: Option<String>,
    last_saved: Option<DateTime<Local>>,
}

impl CounterApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut style = (*cc.egui_ctx.style_of(egui::Theme::Dark)).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_rgb(16, 18, 23);
        style.visuals.window_fill = Color32::from_rgb(24, 27, 33);
        style.visuals.selection.bg_fill = Color32::from_rgb(40, 104, 78);
        style.spacing.item_spacing = egui::vec2(8.0, 10.0);
        cc.egui_ctx.set_style_of(egui::Theme::Dark, style);

        let history_path = storage::default_history_path();
        let (history, load_error) = match storage::load_history(&history_path) {
            Ok(history) => (history, None),
            Err(error) => (History::default(), Some(error)),
        };

        Self {
            tab: Tab::Number,
            history,
            active: None,
            last_finished: None,
            history_path,
            load_error,
            save_error: None,
            last_saved: None,
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Счётчик «ДА»").size(20.0).strong());
                ui.add_space(8.0);
                ui.selectable_value(
                    &mut self.tab,
                    Tab::Number,
                    RichText::new("Число").size(16.0),
                );
                ui.selectable_value(
                    &mut self.tab,
                    Tab::Journal,
                    RichText::new("Журнал").size(16.0),
                );
                ui.selectable_value(
                    &mut self.tab,
                    Tab::History,
                    RichText::new("История").size(16.0),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let now = Local::now().format("%d.%m.%Y  %H:%M:%S").to_string();
                    ui.label(RichText::new(now).monospace().color(MUTED));
                });
            });

            if let Some(error) = &self.load_error {
                ui.label(RichText::new(format!("⚠ История не загружена: {error}")).color(DANGER));
            }
            if let Some(error) = &self.save_error {
                ui.label(RichText::new(format!("⚠ История не сохранена: {error}")).color(DANGER));
            }

            ui.add_space(6.0);
        });
    }

    fn number_tab(&mut self, ui: &mut egui::Ui) {
        let is_active = self.active.is_some();

        let (count, caption, status) = if let Some(active) = &self.active {
            let elapsed = (Local::now() - active.started_at).num_seconds().max(0);
            (
                active.words(),
                "СЛОВО «ДА»",
                format!(
                    "Пара идёт · начало {} · прошло {}",
                    active.started_at.format("%H:%M:%S"),
                    fmt_duration(elapsed)
                ),
            )
        } else if let Some(last) = &self.last_finished {
            (
                last.words as usize,
                "ПОСЛЕДНЯЯ ПАРА",
                format!(
                    "Завершена в {} · {} слов. Новая пара начнётся с 0 — нажмите «+1 ДА»",
                    last.ended_at.format("%H:%M:%S"),
                    last.words
                ),
            )
        } else {
            (
                0,
                "СЛОВО «ДА»",
                "Пара не начата — нажмите «+1 ДА»".to_owned(),
            )
        };

        let average_words = self.history.average_words().map(|value| fmt_num(value, 2));
        let average_rate = self
            .history
            .average_words_per_minute()
            .map(|value| fmt_num(value, 2));
        let average_duration = self
            .history
            .average_duration_secs()
            .map(|value| fmt_duration(value.round() as i64));
        let pairs = self.history.pairs.len();
        let total_words = self.history.total_words();
        let last_saved = self
            .last_saved
            .as_ref()
            .map(|saved| saved.format("%H:%M:%S").to_string());

        let mut add_clicked = false;
        let mut end_clicked = false;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(caption).size(15.0).color(MUTED));
                    ui.label(
                        RichText::new(count.to_string())
                            .size(112.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(RichText::new(status).size(14.0).color(MUTED));
                    ui.add_space(14.0);

                    let add_button = egui::Button::new(
                        RichText::new("+1  ДА")
                            .size(32.0)
                            .strong()
                            .color(ACCENT_DARK),
                    )
                    .fill(ACCENT);
                    add_clicked = ui.add_sized([360.0, 84.0], add_button).clicked();

                    ui.add_space(6.0);
                    end_clicked = ui
                        .add_enabled_ui(is_active, |ui| {
                            ui.add_sized(
                                [360.0, 42.0],
                                egui::Button::new(RichText::new("Конец").size(17.0)),
                            )
                        })
                        .inner
                        .clicked();

                    ui.add_space(22.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("СРЕДНЕЕ ЧИСЛО СЛОВ ЗА ПАРУ")
                            .size(13.0)
                            .color(MUTED),
                    );

                    if let Some(average) = &average_words {
                        ui.label(RichText::new(average).size(40.0).strong());
                        ui.label(
                            RichText::new(format!(
                                "Завершённых пар: {pairs} · всего слов: {total_words}"
                            ))
                            .size(14.0)
                            .color(MUTED),
                        );
                        if let Some(duration) = &average_duration {
                            ui.label(
                                RichText::new(format!("Средняя длительность пары: {duration}"))
                                    .size(14.0)
                                    .color(MUTED),
                            );
                        }
                        if let Some(rate) = &average_rate {
                            ui.label(
                                RichText::new(format!("Средний темп: {rate} слов/мин"))
                                    .size(14.0)
                                    .color(MUTED),
                            );
                        }
                    } else {
                        ui.label(
                            RichText::new(
                                "Пока нет завершённых пар — завершите первую кнопкой «Конец».",
                            )
                            .size(14.0)
                            .color(MUTED),
                        );
                    }

                    if let Some(saved) = &last_saved {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("История сохранена в {saved}"))
                                .size(12.0)
                                .color(MUTED),
                        );
                    }
                });
                ui.add_space(16.0);
            });

        if add_clicked {
            self.add_word();
        }
        if end_clicked {
            self.finish_pair();
        }
    }

    fn journal_tab(&self, ui: &mut egui::Ui) {
        let data = if let Some(active) = &self.active {
            Some(JournalData {
                started_at: &active.started_at,
                ended_at: None,
                duration_secs: (Local::now() - active.started_at).num_seconds().max(0),
                presses: &active.presses,
                active: true,
            })
        } else {
            self.last_finished.as_ref().map(|pair| JournalData {
                started_at: &pair.started_at,
                ended_at: Some(&pair.ended_at),
                duration_secs: pair.duration_secs,
                presses: &pair.presses,
                active: false,
            })
        };

        let Some(data) = data else {
            ui.add_space(50.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Журнал пока пуст").size(26.0).strong());
                ui.label(
                    RichText::new(
                        "Нажмите «+1 ДА» — здесь появятся все нажатия с временем до секунды.",
                    )
                    .size(15.0)
                    .color(MUTED),
                );
            });
            return;
        };

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if data.active {
                ui.label(RichText::new("● ИДЁТ").color(ACCENT).strong());
            } else {
                ui.label(RichText::new("● ЗАВЕРШЕНА").color(MUTED).strong());
            }
            ui.label(
                RichText::new(format!(
                    "Начало: {}",
                    data.started_at.format("%d.%m.%Y %H:%M:%S")
                ))
                .size(14.0),
            );
        });

        if let Some(ended_at) = data.ended_at {
            ui.label(
                RichText::new(format!("Конец:  {}", ended_at.format("%d.%m.%Y %H:%M:%S")))
                    .size(14.0),
            );
        }

        ui.label(
            RichText::new(format!(
                "Слов: {} · длительность: {}",
                data.presses.len(),
                fmt_duration(data.duration_secs)
            ))
            .size(15.0)
            .color(MUTED),
        );

        ui.add_space(6.0);
        ui.separator();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("journal_grid")
                    .num_columns(3)
                    .striped(true)
                    .spacing([28.0, 6.0])
                    .show(ui, |ui| {
                        ui.strong("№");
                        ui.strong("Время");
                        ui.strong("От начала");
                        ui.end_row();

                        for press in data.presses {
                            ui.monospace(press.number.to_string());
                            ui.monospace(press.at.format("%H:%M:%S").to_string());
                            ui.monospace(format!("+{}", fmt_clock(press.elapsed_secs)));
                            ui.end_row();
                        }
                    });
            });
    }

    fn history_tab(&self, ui: &mut egui::Ui) {
        let average = self.history.average_words().map(|value| fmt_num(value, 2));
        let total_words = self.history.total_words();

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("История пар").size(24.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "Пар: {} · слов: {total_words}",
                        self.history.pairs.len()
                    ))
                    .size(14.0)
                    .color(MUTED),
                );
            });
        });

        if let Some(average) = &average {
            ui.label(
                RichText::new(format!("Среднее число слов за пару: {average}"))
                    .size(14.0)
                    .color(MUTED),
            );
        }

        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("JSON: {}", self.history_path.display()))
                .monospace()
                .small()
                .color(MUTED),
        );
        ui.separator();

        if self.history.pairs.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("История пуста").size(24.0).strong());
                ui.label(
                    RichText::new("Завершённые пары появятся здесь и в JSON-файле.")
                        .size(14.0)
                        .color(MUTED),
                );
            });
        } else {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for pair in self.history.pairs.iter().rev() {
                        let title = format!(
                            "Пара #{} · {} · {} слов · {}",
                            pair.id,
                            pair.started_at.format("%d.%m.%Y %H:%M"),
                            pair.words,
                            fmt_duration(pair.duration_secs)
                        );
                        egui::CollapsingHeader::new(RichText::new(title).strong()).show(ui, |ui| {
                            pair_details(ui, pair);
                        });
                    }
                });
        }
    }

    fn add_word(&mut self) {
        let now = now_seconds();
        let session = self.active.get_or_insert_with(|| ActiveSession::new(now));
        session.add_press(now);
    }

    fn finish_pair(&mut self) {
        let Some(active) = self.active.take() else {
            return;
        };

        let now = now_seconds();
        let pair = active.finish(now, self.history.next_id());
        self.history.pairs.push(pair.clone());
        self.last_finished = Some(pair);

        match storage::save_history(&self.history_path, &self.history) {
            Ok(()) => {
                self.save_error = None;
                self.last_saved = Some(now);
            }
            Err(error) => {
                self.save_error = Some(error);
            }
        }
    }
}

impl eframe::App for CounterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Часы и счётчик времени текущей пары должны обновляться без действий мыши.
        ui.ctx().request_repaint_after(Duration::from_millis(500));

        self.top_bar(ui);

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Number => self.number_tab(ui),
            Tab::Journal => self.journal_tab(ui),
            Tab::History => self.history_tab(ui),
        });
    }
}

struct JournalData<'a> {
    started_at: &'a DateTime<Local>,
    ended_at: Option<&'a DateTime<Local>>,
    duration_secs: i64,
    presses: &'a [Press],
    active: bool,
}

fn pair_details(ui: &mut egui::Ui, pair: &PairRecord) {
    ui.label(format!(
        "Начало: {}",
        pair.started_at.format("%d.%m.%Y %H:%M:%S")
    ));
    ui.label(format!(
        "Конец:  {}",
        pair.ended_at.format("%d.%m.%Y %H:%M:%S")
    ));

    let mut summary = format!(
        "Слов: {} · длительность: {}",
        pair.words,
        fmt_duration(pair.duration_secs)
    );
    if let Some(rate) = pair.words_per_minute() {
        summary.push_str(&format!(" · темп: {} слов/мин", fmt_num(rate, 2)));
    }
    ui.label(summary);

    ui.add_space(4.0);
    egui::Grid::new(format!("pair_presses_{}", pair.id))
        .num_columns(3)
        .striped(true)
        .spacing([24.0, 4.0])
        .show(ui, |ui| {
            ui.strong("№");
            ui.strong("Время");
            ui.strong("От начала");
            ui.end_row();

            for press in &pair.presses {
                ui.monospace(press.number.to_string());
                ui.monospace(press.at.format("%H:%M:%S").to_string());
                ui.monospace(format!("+{}", fmt_clock(press.elapsed_secs)));
                ui.end_row();
            }
        });
    ui.add_space(6.0);
}

fn fmt_num(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}").replace('.', ",")
}

fn fmt_duration(total_secs: i64) -> String {
    let total = total_secs.max(0);
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;

    if hours > 0 {
        format!("{hours} ч {minutes:02} мин {seconds:02} с")
    } else if minutes > 0 {
        format!("{minutes} мин {seconds:02} с")
    } else {
        format!("{seconds} с")
    }
}

fn fmt_clock(total_secs: i64) -> String {
    let total = total_secs.max(0);
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;

    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}
