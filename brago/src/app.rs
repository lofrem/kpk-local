use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Local};
use eframe::egui::{self, Align, Color32, Layout, RichText};

use crate::config;
use crate::model::{ActiveSession, Bet, History, PairRecord, Press, now_seconds};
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

#[derive(Clone, Default)]
struct BetInput {
    name: String,
    expected: String,
    /// Дополнительное число, которое можно прибавить к ставке одной кнопкой.
    add: String,
}

pub struct CounterApp {
    tab: Tab,
    history: History,
    active: Option<ActiveSession>,
    last_finished: Option<PairRecord>,
    history_dir: PathBuf,
    history_path: PathBuf,
    dir_input: String,
    bets: Vec<BetInput>,
    load_error: Option<String>,
    save_error: Option<String>,
    settings_error: Option<String>,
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

        let default_dir = storage::default_history_dir();
        let (history_dir, settings_error) = match config::load() {
            Ok(config) => match config.history_dir {
                Some(dir) => {
                    let dir = PathBuf::from(dir);
                    if dir.is_dir() {
                        (dir, None)
                    } else {
                        let message = format!(
                            "Папка истории из настроек недоступна: {}. Используется {}",
                            dir.display(),
                            default_dir.display()
                        );
                        (default_dir, Some(message))
                    }
                }
                None => (default_dir, None),
            },
            Err(error) => (default_dir, Some(error)),
        };

        let history_path = history_dir.join(storage::HISTORY_FILE_NAME);
        let dir_input = history_dir.display().to_string();
        let (history, load_error) = match storage::load_history(&history_path) {
            Ok(history) => (history, None),
            Err(error) => (History::default(), Some(error)),
        };

        Self {
            tab: Tab::Number,
            history,
            active: None,
            last_finished: None,
            history_dir,
            history_path,
            dir_input,
            bets: vec![BetInput::default()],
            load_error,
            save_error: None,
            settings_error,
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
            if let Some(error) = &self.settings_error {
                ui.label(RichText::new(format!("⚠ {error}")).color(DANGER));
            }

            ui.add_space(6.0);
        });
    }

    fn number_tab(&mut self, ui: &mut egui::Ui) {
        let is_active = self.active.is_some();

        let mut bets = std::mem::take(&mut self.bets);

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

        let active_forecast = self
            .active
            .as_ref()
            .map(|active| (active.words() as u32, collect_bets(&bets)));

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
                    ui.add_space(12.0);

                    ui.allocate_ui_with_layout(
                        egui::vec2(520.0, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(520.0);
                            ui.label(RichText::new("СТАВКИ").size(12.0).color(MUTED));
                            ui.label(
                                RichText::new(
                                    "Имя и ожидаемое число «да»; пустые строки не сохраняются. Можно дописать число и нажать «+», чтобы прибавить к ставке.",
                                )
                                .size(11.0)
                                .color(MUTED),
                            );
                            ui.add_space(2.0);

                            let mut remove_bet = None;
                            for (index, bet) in bets.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [180.0, 26.0],
                                        egui::TextEdit::singleline(&mut bet.name).hint_text("имя"),
                                    );
                                    ui.add_sized(
                                        [80.0, 26.0],
                                        egui::TextEdit::singleline(&mut bet.expected)
                                            .hint_text("число")
                                            .char_limit(6),
                                    );
                                    ui.add_sized(
                                        [70.0, 26.0],
                                        egui::TextEdit::singleline(&mut bet.add)
                                            .hint_text("+N")
                                            .char_limit(6),
                                    );
                                    if ui
                                        .button("+")
                                        .on_hover_text("Прибавить дополнительное число к ставке")
                                        .clicked()
                                    {
                                        apply_bet_add(bet);
                                    }
                                    if ui.button("×").on_hover_text("Удалить ставку").clicked()
                                    {
                                        remove_bet = Some(index);
                                    }
                                });
                            }
                            if let Some(index) = remove_bet {
                                bets.remove(index);
                            }
                            if ui.button("+ Добавить ставку").clicked() {
                                bets.push(BetInput::default());
                            }

                            if let Some((actual, saved_bets)) = &active_forecast
                                && !saved_bets.is_empty()
                            {
                                ui.add_space(4.0);
                                for bet in saved_bets {
                                    let name = if bet.name.is_empty() {
                                        "Без имени"
                                    } else {
                                        &bet.name
                                    };
                                    ui.label(
                                        RichText::new(format!(
                                            "{name}: ставка {} · факт {actual} · {}",
                                            bet.expected_words,
                                            forecast_diff(*actual, bet.expected_words)
                                        ))
                                        .size(12.0)
                                        .color(MUTED),
                                    );
                                }
                            }
                        },
                    );

                    ui.add_space(12.0);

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

        for bet in &mut bets {
            bet.expected.retain(|character| character.is_ascii_digit());
            bet.add.retain(|character| character.is_ascii_digit());
        }
        self.bets = bets;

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
                bets: collect_bets(&self.bets),
            })
        } else {
            self.last_finished.as_ref().map(|pair| JournalData {
                started_at: &pair.started_at,
                ended_at: Some(&pair.ended_at),
                duration_secs: pair.duration_secs,
                presses: &pair.presses,
                active: false,
                bets: pair.bets.clone(),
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

        if !data.bets.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new("СТАВКИ").size(12.0).color(MUTED));
            egui::Grid::new("journal_bets")
                .num_columns(4)
                .striped(true)
                .spacing([18.0, 4.0])
                .show(ui, |ui| {
                    ui.strong("Имя");
                    ui.strong("Ставка");
                    ui.strong("Факт");
                    ui.strong("Отклонение");
                    ui.end_row();

                    for bet in &data.bets {
                        ui.label(if bet.name.is_empty() {
                            "—"
                        } else {
                            bet.name.as_str()
                        });
                        ui.monospace(bet.expected_words.to_string());
                        ui.monospace(data.presses.len().to_string());
                        ui.label(forecast_diff(data.presses.len() as u32, bet.expected_words));
                        ui.end_row();
                    }
                });
        }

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

    fn history_tab(&mut self, ui: &mut egui::Ui) {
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

        let mut choose_folder = false;
        let mut apply_path = false;
        let mut reset_path = false;

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("ПАПКА ИСТОРИИ").size(12.0).color(MUTED));
            if ui.button("Выбрать папку…").clicked() {
                choose_folder = true;
            }
            if ui.button("По умолчанию").clicked() {
                reset_path = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Путь:");
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.dir_input)
                    .desired_width((ui.available_width() - 110.0).max(120.0))
                    .hint_text("папка для history.json"),
            );
            let enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if ui.button("Применить").clicked() || enter {
                apply_path = true;
            }
        });
        ui.label(
            RichText::new(format!("JSON: {}", self.history_path.display()))
                .monospace()
                .small()
                .color(MUTED),
        );

        ui.add_space(4.0);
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
                        let mut title = format!(
                            "Пара #{} · {}",
                            pair.id,
                            pair.started_at.format("%d.%m.%Y %H:%M")
                        );
                        title.push_str(&format!(" · {} слов", pair.words));
                        if !pair.bets.is_empty() {
                            title.push_str(&format!(" · ставок: {}", pair.bets.len()));
                        }
                        title.push_str(&format!(" · {}", fmt_duration(pair.duration_secs)));

                        egui::CollapsingHeader::new(RichText::new(title).strong()).show(ui, |ui| {
                            pair_details(ui, pair);
                        });
                    }
                });
        }

        if choose_folder
            && let Some(dir) = rfd::FileDialog::new()
                .set_directory(&self.history_dir)
                .pick_folder()
        {
            self.change_history_dir(dir);
        }
        if reset_path {
            self.change_history_dir(storage::default_history_dir());
        }
        if apply_path {
            let input = self.dir_input.trim();
            if input.is_empty() {
                self.settings_error = Some("путь к папке истории пуст".to_owned());
            } else {
                self.change_history_dir(path_from_input(input));
            }
        }
    }

    fn change_history_dir(&mut self, dir: PathBuf) {
        let dir = match storage::prepare_history_dir(&dir) {
            Ok(dir) => dir,
            Err(error) => {
                self.settings_error = Some(error);
                return;
            }
        };

        let path = dir.join(storage::HISTORY_FILE_NAME);
        if path == self.history_path {
            self.dir_input = dir.display().to_string();
            return;
        }

        if path.exists() {
            match storage::load_history(&path) {
                Ok(history) => {
                    self.history = history;
                    self.last_finished = None;
                    self.load_error = None;
                    self.last_saved = None;
                }
                Err(error) => {
                    self.settings_error = Some(error);
                    return;
                }
            }
        } else if let Err(error) = storage::save_history(&path, &self.history) {
            self.settings_error = Some(error);
            return;
        }

        self.history_dir = dir.clone();
        self.history_path = path;
        self.dir_input = dir.display().to_string();
        self.save_error = None;
        self.last_saved = None;

        match config::save_history_dir(&dir) {
            Ok(()) => self.settings_error = None,
            Err(error) => {
                self.settings_error = Some(format!(
                    "Папка изменена, но настройка не сохранена: {error}"
                ));
            }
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
        let bets = collect_bets(&self.bets);
        let pair = active.finish(now, self.history.next_id(), bets);
        self.history.pairs.push(pair.clone());
        self.last_finished = Some(pair);
        self.bets = vec![BetInput::default()];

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
    bets: Vec<Bet>,
}

fn pair_details(ui: &mut egui::Ui, pair: &PairRecord) {
    if !pair.bets.is_empty() {
        ui.label(RichText::new("Ставки").strong());
        ui.add_space(2.0);
        egui::Grid::new(format!("pair_bets_{}", pair.id))
            .num_columns(4)
            .striped(true)
            .spacing([18.0, 4.0])
            .show(ui, |ui| {
                ui.strong("Имя");
                ui.strong("Ставка");
                ui.strong("Факт");
                ui.strong("Отклонение");
                ui.end_row();

                for bet in &pair.bets {
                    ui.label(if bet.name.is_empty() {
                        "—"
                    } else {
                        bet.name.as_str()
                    });
                    ui.monospace(bet.expected_words.to_string());
                    ui.monospace(pair.words.to_string());
                    ui.label(forecast_diff(pair.words, bet.expected_words));
                    ui.end_row();
                }
            });
        ui.add_space(4.0);
    }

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

fn collect_bets(inputs: &[BetInput]) -> Vec<Bet> {
    inputs
        .iter()
        .filter_map(|input| {
            parse_expected(&input.expected).map(|expected_words| Bet {
                name: input.name.trim().to_owned(),
                expected_words,
            })
        })
        .collect()
}

fn parse_expected(input: &str) -> Option<u32> {
    let input = input.trim();
    if input.is_empty() {
        None
    } else {
        input.parse().ok()
    }
}

fn apply_bet_add(bet: &mut BetInput) {
    let Some(add) = parse_expected(&bet.add) else {
        return;
    };
    let base = parse_expected(&bet.expected).unwrap_or(0);
    bet.expected = base.saturating_add(add).to_string();
    bet.add.clear();
}

fn forecast_diff(actual: u32, expected: u32) -> String {
    match actual as i64 - expected as i64 {
        0 => "точно по прогнозу".to_owned(),
        difference if difference > 0 => format!("больше прогноза на {difference}"),
        difference => format!("меньше прогноза на {}", -difference),
    }
}

fn path_from_input(input: &str) -> PathBuf {
    let input = input.trim();
    if input == "~"
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home);
    }
    if let Some(rest) = input.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(input)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expected_number_is_optional_and_trimmed() {
        assert_eq!(parse_expected(""), None);
        assert_eq!(parse_expected("   "), None);
        assert_eq!(parse_expected(" 20 "), Some(20));
        assert_eq!(parse_expected("0"), Some(0));
        assert_eq!(parse_expected("двадцать"), None);
    }

    #[test]
    fn forecast_difference_is_described_in_words() {
        assert_eq!(forecast_diff(10, 10), "точно по прогнозу");
        assert_eq!(forecast_diff(13, 10), "больше прогноза на 3");
        assert_eq!(forecast_diff(8, 10), "меньше прогноза на 2");
    }

    #[test]
    fn several_bets_are_collected_and_incomplete_rows_ignored() {
        let inputs = vec![
            BetInput {
                name: " Иван ".to_owned(),
                expected: " 20 ".to_owned(),
                add: String::new(),
            },
            BetInput {
                name: "Пётр".to_owned(),
                expected: String::new(),
                add: String::new(),
            },
            BetInput {
                name: String::new(),
                expected: "8".to_owned(),
                add: String::new(),
            },
            BetInput {
                name: "Анна".to_owned(),
                expected: "много".to_owned(),
                add: String::new(),
            },
        ];

        let bets = collect_bets(&inputs);

        assert_eq!(
            bets,
            vec![
                Bet {
                    name: "Иван".to_owned(),
                    expected_words: 20,
                },
                Bet {
                    name: String::new(),
                    expected_words: 8,
                },
            ]
        );
    }

    #[test]
    fn add_value_is_applied_to_bet_and_cleared() {
        let mut bet = BetInput {
            name: "Иван".to_owned(),
            expected: "10".to_owned(),
            add: "5".to_owned(),
        };
        apply_bet_add(&mut bet);
        assert_eq!(bet.expected, "15");
        assert_eq!(bet.add, "");

        bet.add = "2".to_owned();
        apply_bet_add(&mut bet);
        assert_eq!(bet.expected, "17");

        // Empty base is treated as 0.
        let mut empty = BetInput {
            name: String::new(),
            expected: String::new(),
            add: "7".to_owned(),
        };
        apply_bet_add(&mut empty);
        assert_eq!(empty.expected, "7");
        assert_eq!(empty.add, "");

        // Invalid add does nothing.
        let mut bad = BetInput {
            name: String::new(),
            expected: "3".to_owned(),
            add: "x".to_owned(),
        };
        apply_bet_add(&mut bad);
        assert_eq!(bad.expected, "3");
        assert_eq!(bad.add, "x");
    }
}
