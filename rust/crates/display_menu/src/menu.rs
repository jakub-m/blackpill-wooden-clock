use embedded_graphics::{
    mono_font::{ascii, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};
use minimal_datetime::datetime::{DateTime, Span};

use crate::{
    buf::write_into,
    displayable::DrawableMenuItem,
    navigable_menu::{ItemId, Menu, MenuBuilder},
    traits::{Diagnostics, GetAlert, GetNow, GetTimeStyle},
};

pub const MENU_SIZE: usize = 39;

/// Concrete types of menu items. Like, text, particular icon, etc.
#[derive(Debug)]
pub enum MenuItemType<'a> {
    /// A static text.
    StaticText(&'a str),
    // Displays time in the settings menu.
    Time(TimeHighlight),
    // Displays date in the settings menu.
    Date(Highlight),
    // Diagnostic flags that fill the whole screen, instead of the menu.
    Diagnostics,
    // Name of the current style of the time, edited with the knob.
    TimeStyle,
    AlertDate(Highlight),
    AlertTime(TimeHighlight),
    AlertState,
}

/// Specific items in the menu that require extra handling later.
pub struct MenuItems {
    pub back_to_main: ItemId,
    pub time_set: TimeSetMenuItems,
    pub alert_set: AlertSetMenuItems,
    pub display: DisplayMenuItems,
    pub system: SystemMenuItems,
}

pub struct SystemMenuItems {
    pub test_alert: ItemId,
    pub alert_in_five_seconds: ItemId,
}

/// Items of the display menu that the knob edits.
pub struct DisplayMenuItems {
    pub time_style: ItemId,
}

/// Items of the set time menu that the knob edits.
pub struct TimeSetMenuItems {
    pub set_yy: ItemId,
    pub set_mm: ItemId,
    pub set_dd: ItemId,
    pub set_hour: ItemId,
    pub set_minute: ItemId,
}

impl TimeSetMenuItems {
    pub fn step(&self, cursor: ItemId) -> Option<Span> {
        field_step(
            cursor,
            [
                self.set_yy,
                self.set_mm,
                self.set_dd,
                self.set_hour,
                self.set_minute,
            ],
        )
    }
}

pub struct AlertSetMenuItems {
    pub state: ItemId,
    pub choose_unset: ItemId,
    pub choose_disabled: ItemId,
    pub choose_enabled: ItemId,
    pub set_yy: ItemId,
    pub set_mm: ItemId,
    pub set_dd: ItemId,
    pub set_hour: ItemId,
    pub set_minute: ItemId,
}

impl AlertSetMenuItems {
    pub fn step(&self, cursor: ItemId) -> Option<Span> {
        field_step(
            cursor,
            [
                self.set_yy,
                self.set_mm,
                self.set_dd,
                self.set_hour,
                self.set_minute,
            ],
        )
    }
}

fn field_step(cursor: ItemId, [yy, mm, dd, hour, minute]: [ItemId; 5]) -> Option<Span> {
    if cursor == yy {
        Some(Span::years(1))
    } else if cursor == mm {
        Some(Span::months(1))
    } else if cursor == dd {
        Some(Span::days(1))
    } else if cursor == hour {
        Some(Span::hours(1))
    } else if cursor == minute {
        Some(Span::minutes(1))
    } else {
        None
    }
}

pub fn build_menu() -> (Menu<MenuItemType<'static>, MENU_SIZE>, MenuItems) {
    let mut builder = Menu::<MenuItemType<'static>, MENU_SIZE>::builder();

    // main menu
    let [node_back_to_main, node_set_datetime, node_set_alert, node_display, node_system] =
        builder.items();
    builder
        .arrange_within_level(&[
            node_back_to_main,
            node_set_datetime,
            node_set_alert,
            node_display,
            node_system,
        ])
        .unwrap();
    builder
        .set_value(node_back_to_main, MenuItemType::StaticText("back"))
        .unwrap();
    builder
        .set_value(node_set_datetime, MenuItemType::StaticText("time"))
        .unwrap();
    builder
        .set_value(node_set_alert, MenuItemType::StaticText("alert"))
        .unwrap();

    builder
        .set_value(node_display, MenuItemType::StaticText("display"))
        .unwrap();
    builder
        .set_value(node_system, MenuItemType::StaticText("system"))
        .unwrap();

    let [node_display_back, node_style, node_style_select] = builder.items();
    builder.bridge(node_display, node_display_back).unwrap();
    builder
        .arrange_within_level(&[node_display_back, node_style])
        .unwrap();
    builder
        .set_value(node_display_back, MenuItemType::StaticText("back"))
        .unwrap();
    builder
        .set_value(node_style, MenuItemType::StaticText("style"))
        .unwrap();
    builder.bridge(node_style, node_style_select).unwrap();
    builder
        .set_value(node_style_select, MenuItemType::TimeStyle)
        .unwrap();

    let time_set = build_time_set_menu_items(&mut builder, node_set_datetime);

    let alert_set = build_alert_set_menu_items(&mut builder, node_set_alert);

    let [node_system_back, node_diagnostics, node_diagnostics_screen, node_test_alert, node_alert_in_five_seconds] =
        builder.items();
    builder.bridge(node_system, node_system_back).unwrap();
    builder
        .arrange_within_level(&[
            node_system_back,
            node_diagnostics,
            node_test_alert,
            node_alert_in_five_seconds,
        ])
        .unwrap();
    builder
        .set_value(node_system_back, MenuItemType::StaticText("back"))
        .unwrap();
    builder
        .set_value(node_diagnostics, MenuItemType::StaticText("diagnostics"))
        .unwrap();
    builder
        .set_value(node_test_alert, MenuItemType::StaticText("test alert"))
        .unwrap();
    builder
        .set_value(
            node_alert_in_five_seconds,
            MenuItemType::StaticText("alert +5s"),
        )
        .unwrap();
    builder
        .bridge(node_diagnostics, node_diagnostics_screen)
        .unwrap();
    builder
        .set_value(node_diagnostics_screen, MenuItemType::Diagnostics)
        .unwrap();

    let menu = builder.build().unwrap();
    (
        menu,
        MenuItems {
            back_to_main: node_back_to_main,
            time_set,
            alert_set,
            display: DisplayMenuItems {
                time_style: node_style_select,
            },
            system: SystemMenuItems {
                test_alert: node_test_alert,
                alert_in_five_seconds: node_alert_in_five_seconds,
            },
        },
    )
}

fn build_time_set_menu_items(
    builder: &mut MenuBuilder<MenuItemType<'static>, MENU_SIZE>,
    node_set_datetime: ItemId,
) -> TimeSetMenuItems {
    let [node_set_datetime_back, node_year, node_month, node_day, node_hour, node_minute, node_set_yy, node_set_mm, node_set_dd, node_set_hour, node_set_minute] =
        builder.items();

    builder
        .bridge(node_set_datetime, node_set_datetime_back)
        .unwrap();
    builder
        .arrange_within_level(&[
            node_set_datetime_back,
            node_year,
            node_month,
            node_day,
            node_hour,
            node_minute,
        ])
        .unwrap();
    builder
        .set_value(node_set_datetime_back, MenuItemType::StaticText("back"))
        .unwrap();
    builder
        .set_value(node_year, MenuItemType::StaticText("year"))
        .unwrap();
    builder
        .set_value(node_month, MenuItemType::StaticText("month"))
        .unwrap();
    builder
        .set_value(node_day, MenuItemType::StaticText("day"))
        .unwrap();
    builder
        .set_value(node_hour, MenuItemType::StaticText("hour"))
        .unwrap();
    builder
        .set_value(node_minute, MenuItemType::StaticText("minute"))
        .unwrap();

    builder.bridge(node_year, node_set_yy).unwrap();
    builder
        .set_value(node_set_yy, MenuItemType::Date(Highlight::DateHiYear))
        .unwrap();
    builder.bridge(node_month, node_set_mm).unwrap();
    builder
        .set_value(node_set_mm, MenuItemType::Date(Highlight::DateHiMonth))
        .unwrap();
    builder.bridge(node_day, node_set_dd).unwrap();
    builder
        .set_value(node_set_dd, MenuItemType::Date(Highlight::DateHiDay))
        .unwrap();
    builder.bridge(node_hour, node_set_hour).unwrap();
    builder
        .set_value(node_set_hour, MenuItemType::Time(TimeHighlight::TimeHiHour))
        .unwrap();
    builder.bridge(node_minute, node_set_minute).unwrap();
    builder
        .set_value(
            node_set_minute,
            MenuItemType::Time(TimeHighlight::TimeHiMinute),
        )
        .unwrap();

    TimeSetMenuItems {
        set_yy: node_set_yy,
        set_mm: node_set_mm,
        set_dd: node_set_dd,
        set_hour: node_set_hour,
        set_minute: node_set_minute,
    }
}

fn build_alert_set_menu_items(
    builder: &mut MenuBuilder<MenuItemType<'static>, MENU_SIZE>,
    node_set_alert: ItemId,
) -> AlertSetMenuItems {
    let [node_alert_back, node_state, node_year, node_month, node_day, node_hour, node_minute, node_choose_unset, node_choose_disabled, node_choose_enabled, node_set_yy, node_set_mm, node_set_dd, node_set_hour, node_set_minute] =
        builder.items();

    builder.bridge(node_set_alert, node_alert_back).unwrap();
    builder
        .arrange_within_level(&[
            node_alert_back,
            node_state,
            node_year,
            node_month,
            node_day,
            node_hour,
            node_minute,
        ])
        .unwrap();
    builder
        .set_value(node_alert_back, MenuItemType::StaticText("back"))
        .unwrap();
    builder
        .set_value(node_state, MenuItemType::AlertState)
        .unwrap();
    builder
        .set_value(node_year, MenuItemType::StaticText("year"))
        .unwrap();
    builder
        .set_value(node_month, MenuItemType::StaticText("month"))
        .unwrap();
    builder
        .set_value(node_day, MenuItemType::StaticText("day"))
        .unwrap();
    builder
        .set_value(node_hour, MenuItemType::StaticText("hour"))
        .unwrap();
    builder
        .set_value(node_minute, MenuItemType::StaticText("minute"))
        .unwrap();

    builder.bridge(node_state, node_choose_unset).unwrap();
    builder
        .arrange_within_level(&[node_choose_unset, node_choose_disabled, node_choose_enabled])
        .unwrap();
    builder
        .set_value(node_choose_unset, MenuItemType::StaticText("unset"))
        .unwrap();
    builder
        .set_value(node_choose_disabled, MenuItemType::StaticText("disabled"))
        .unwrap();
    builder
        .set_value(node_choose_enabled, MenuItemType::StaticText("enabled"))
        .unwrap();
    builder.bridge(node_year, node_set_yy).unwrap();
    builder
        .set_value(node_set_yy, MenuItemType::AlertDate(Highlight::DateHiYear))
        .unwrap();
    builder.bridge(node_month, node_set_mm).unwrap();
    builder
        .set_value(node_set_mm, MenuItemType::AlertDate(Highlight::DateHiMonth))
        .unwrap();
    builder.bridge(node_day, node_set_dd).unwrap();
    builder
        .set_value(node_set_dd, MenuItemType::AlertDate(Highlight::DateHiDay))
        .unwrap();
    builder.bridge(node_hour, node_set_hour).unwrap();
    builder
        .set_value(
            node_set_hour,
            MenuItemType::AlertTime(TimeHighlight::TimeHiHour),
        )
        .unwrap();
    builder.bridge(node_minute, node_set_minute).unwrap();
    builder
        .set_value(
            node_set_minute,
            MenuItemType::AlertTime(TimeHighlight::TimeHiMinute),
        )
        .unwrap();

    AlertSetMenuItems {
        state: node_state,
        choose_unset: node_choose_unset,
        choose_disabled: node_choose_disabled,
        choose_enabled: node_choose_enabled,
        set_yy: node_set_yy,
        set_mm: node_set_mm,
        set_dd: node_set_dd,
        set_hour: node_set_hour,
        set_minute: node_set_minute,
    }
}

pub fn menu_text_style(selected: bool) -> MonoTextStyle<'static, BinaryColor> {
    let mut style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On);
    if selected {
        style.text_color = Some(BinaryColor::Off);
        style.background_color = Some(BinaryColor::On);
    }
    style
}

/// Parts of a date that can be highlighted. The highlighted characters are drawn
/// in reverse colours.
#[derive(Debug, Clone, Copy)]
pub enum Highlight {
    /// Show date only.
    Date,
    /// Show date, highlight year.
    DateHiYear,
    /// Show date, highlight month.
    DateHiMonth,
    /// Show date, highlight day.
    DateHiDay,
}

impl Highlight {
    fn highlighted_chars(&self) -> core::ops::Range<usize> {
        match self {
            Highlight::Date => 0..0,
            Highlight::DateHiYear => 0..4,
            Highlight::DateHiMonth => 5..7,
            Highlight::DateHiDay => 8..10,
        }
    }
}

const DATE_TIME_DRAWABLE_BUFFER_SIZE: usize = 10;

pub struct DateTimeDrawableWithHighlight {
    pub date_time: DateTime,
    /// Says which part of the date is highlighted.
    pub style: Highlight,
}

fn ymd_text(date_time: DateTime, buffer: &mut [u8; DATE_TIME_DRAWABLE_BUFFER_SIZE]) -> &str {
    let c = date_time;
    let len = write_into(
        buffer,
        format_args!(
            "{:04}-{:02}-{:02}",
            2000 + u16::from(c.year),
            c.month,
            c.day
        ),
    );
    core::str::from_utf8(&buffer[..len]).expect("date is ASCII")
}

fn draw_highlighted_chars<D>(
    target: &mut D,
    text: &str,
    highlighted: core::ops::Range<usize>,
) -> Result<(), D::Error>
where
    D: DrawTarget<Color = BinaryColor>,
{
    let font = &ascii::FONT_6X10;
    let advance = (font.character_size.width + font.character_spacing) as i32;
    for index in 0..text.len() {
        Text::new(
            &text[index..index + 1],
            Point::new(index as i32 * advance, 0),
            menu_text_style(highlighted.contains(&index)),
        )
        .draw(target)?;
    }
    Ok(())
}

fn highlighted_text_bounding_box(char_count: u32) -> Rectangle {
    let font = &ascii::FONT_6X10;
    let advance = font.character_size.width + font.character_spacing;
    Rectangle::new(
        Point::zero(),
        Size::new(advance * char_count, font.character_size.height),
    )
}

impl Drawable for DateTimeDrawableWithHighlight {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        let mut buffer = [0u8; DATE_TIME_DRAWABLE_BUFFER_SIZE];
        let text = ymd_text(self.date_time, &mut buffer);
        draw_highlighted_chars(target, text, self.style.highlighted_chars())
    }
}

impl Dimensions for DateTimeDrawableWithHighlight {
    fn bounding_box(&self) -> Rectangle {
        highlighted_text_bounding_box(DATE_TIME_DRAWABLE_BUFFER_SIZE as u32)
    }
}

/// Parts of the time that can be highlighted. The highlighted characters are drawn
/// in reverse colours.
#[derive(Debug, Clone, Copy)]
pub enum TimeHighlight {
    /// Show time only.
    Time,
    /// Show time, highlight hour.
    TimeHiHour,
    /// Show time, highlight minute.
    TimeHiMinute,
}

impl TimeHighlight {
    fn highlighted_chars(&self) -> core::ops::Range<usize> {
        match self {
            TimeHighlight::Time => 0..0,
            TimeHighlight::TimeHiHour => 0..2,
            TimeHighlight::TimeHiMinute => 3..5,
        }
    }
}

const TIME_DRAWABLE_BUFFER_SIZE: usize = 5;

pub struct TimeDrawableWithHighlight {
    pub time: DateTime,
    /// Says which part of the time is highlighted.
    pub style: TimeHighlight,
}

fn hh_mm_text(time: DateTime, buffer: &mut [u8; TIME_DRAWABLE_BUFFER_SIZE]) -> &str {
    let c = time;
    let len = write_into(buffer, format_args!("{:02}:{:02}", c.hour, c.minute));
    core::str::from_utf8(&buffer[..len]).expect("HH:MM is ASCII")
}

impl Drawable for TimeDrawableWithHighlight {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        let mut buffer = [0u8; TIME_DRAWABLE_BUFFER_SIZE];
        let text = hh_mm_text(self.time, &mut buffer);
        draw_highlighted_chars(target, text, self.style.highlighted_chars())
    }
}

impl Dimensions for TimeDrawableWithHighlight {
    fn bounding_box(&self) -> Rectangle {
        highlighted_text_bounding_box(TIME_DRAWABLE_BUFFER_SIZE as u32)
    }
}

pub struct DiagnosticsDrawable<'a> {
    source: &'a dyn Diagnostics,
}

const DIAGNOSTICS_LINE_HEIGHT: i32 = 8;
const DIAGNOSTICS_LINE_BUFFER_SIZE: usize = 32;

impl Drawable for DiagnosticsDrawable<'_> {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        let style = MonoTextStyle::new(&ascii::FONT_5X8, BinaryColor::On);
        let mut result = Ok(());
        let mut line = 0;
        self.source.for_each_flag(&mut |name, value| {
            if !value || result.is_err() {
                return;
            }
            let mut buffer = [0u8; DIAGNOSTICS_LINE_BUFFER_SIZE];
            let len = write_into(&mut buffer, format_args!("{}", name));
            let text = core::str::from_utf8(&buffer[..len]).expect("flag line is ASCII");
            result = Text::with_baseline(
                text,
                Point::new(0, line * DIAGNOSTICS_LINE_HEIGHT),
                style,
                Baseline::Top,
            )
            .draw(target)
            .map(|_| ());
            line += 1;
        });
        result
    }
}

impl Dimensions for DiagnosticsDrawable<'_> {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::zero(), Size::new(128, 64))
    }
}

pub enum MenuDrawable<'a> {
    Text(Text<'a, MonoTextStyle<'static, BinaryColor>>),
    Time(TimeDrawableWithHighlight),
    Date(DateTimeDrawableWithHighlight),
    Diagnostics(DiagnosticsDrawable<'a>),
}

impl Drawable for MenuDrawable<'_> {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        match self {
            MenuDrawable::Text(text) => text.draw(target).map(|_| ()),
            MenuDrawable::Time(time) => time.draw(target),
            MenuDrawable::Date(date) => date.draw(target),
            MenuDrawable::Diagnostics(diagnostics) => diagnostics.draw(target),
        }
    }
}

impl Dimensions for MenuDrawable<'_> {
    fn bounding_box(&self) -> Rectangle {
        match self {
            MenuDrawable::Text(text) => text.bounding_box(),
            MenuDrawable::Time(time) => time.bounding_box(),
            MenuDrawable::Date(date) => date.bounding_box(),
            MenuDrawable::Diagnostics(diagnostics) => diagnostics.bounding_box(),
        }
    }
}

impl<S: GetNow + Diagnostics + GetTimeStyle + GetAlert> DrawableMenuItem<S> for MenuItemType<'_> {
    fn get_drawable<'a>(
        &'a self,
        selected: bool,
        app_state: &'a S,
    ) -> impl Drawable<Color = BinaryColor> + Dimensions {
        match self {
            MenuItemType::StaticText(text) => {
                MenuDrawable::Text(Text::new(text, Point::zero(), menu_text_style(selected)))
            }
            MenuItemType::Time(highlight) => MenuDrawable::Time(TimeDrawableWithHighlight {
                time: app_state.get_now(),
                style: *highlight,
            }),
            MenuItemType::Date(highlight) => MenuDrawable::Date(DateTimeDrawableWithHighlight {
                date_time: app_state.get_now(),
                style: *highlight,
            }),
            MenuItemType::TimeStyle => MenuDrawable::Text(Text::new(
                app_state.get_time_style().name(),
                Point::zero(),
                menu_text_style(true),
            )),
            MenuItemType::AlertDate(highlight) => {
                MenuDrawable::Date(DateTimeDrawableWithHighlight {
                    date_time: app_state
                        .get_desired_alert_time_state()
                        .time()
                        .unwrap_or_else(|| app_state.get_now()),
                    style: *highlight,
                })
            }
            MenuItemType::AlertTime(highlight) => MenuDrawable::Time(TimeDrawableWithHighlight {
                time: app_state
                    .get_desired_alert_time_state()
                    .time()
                    .unwrap_or_else(|| app_state.get_now()),
                style: *highlight,
            }),
            MenuItemType::AlertState => MenuDrawable::Text(Text::new(
                app_state.get_desired_alert_time_state().name(),
                Point::zero(),
                menu_text_style(selected),
            )),
            MenuItemType::Diagnostics => {
                MenuDrawable::Diagnostics(DiagnosticsDrawable { source: app_state })
            }
        }
    }

    fn is_full_screen(&self) -> bool {
        matches!(self, MenuItemType::Diagnostics)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigable_menu::Dir;

    #[test]
    fn display_style_is_reachable_from_main_menu() {
        let (menu, items) = build_menu();
        let mut cursor = menu.get_init_item_id();
        for dir in [
            Dir::Foreward,
            Dir::Foreward,
            Dir::Foreward,
            Dir::Bridge,
            Dir::Foreward,
            Dir::Bridge,
        ] {
            assert!(menu.navigate_mut(&mut cursor, dir));
        }
        assert_eq!(cursor, items.display.time_style);
        assert!(menu.navigate_mut(&mut cursor, Dir::Bridge));
        assert!(matches!(
            menu.get_item_value(cursor),
            Some(MenuItemType::StaticText("style"))
        ));
    }
}
