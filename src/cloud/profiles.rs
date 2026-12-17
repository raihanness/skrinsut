use super::*;

const HEADER: &str = "skrinsut-profiles-v1";
const BROKEN: &str =
    "Could not read cloud.ini. Check the file before changing your server settings.";
const MAX: usize = 64;
#[derive(Clone, PartialEq)]
pub(super) struct Profile {
    pub name: String,
    pub settings: Settings,
}
impl Profile {
    pub fn new(name: &str, settings: Settings) -> Outcome<Self> {
        let name = name.trim();
        if name.chars().count() > 48 || name.chars().any(char::is_control) {
            return Err("Choose a name of up to 48 characters.");
        }
        Ok(Self {
            name: name.into(),
            settings,
        })
    }
    fn label(&self) -> String {
        let host = self.settings.authority();
        if self.name.is_empty() || self.name == host {
            host.into()
        } else {
            format!("{}  ({host})", self.name)
        }
    }
}

#[derive(Default, Clone, PartialEq)]
pub struct Profiles {
    items: Vec<Profile>,
    active: Option<usize>,
}
impl Profiles {
    #[cfg(test)]
    pub fn example() -> Self {
        let mut p = Self::parse(&format!(
            "server=https://shots.example.com\ntoken={}\nexpiry=day\n",
            "x".repeat(40)
        ))
        .unwrap();
        p.items[0].name = "Home".into();
        p
    }
    fn parse(data: &str) -> Outcome<Self> {
        if data.starts_with("server=") {
            let mut list = Self::default();
            list.update(None, Profile::new("", Settings::parse(data)?)?)?;
            return Ok(list);
        }
        let mut lines = data.lines();
        if lines.next() != Some(HEADER) {
            return Err(BROKEN);
        }
        let active = match lines
            .next()
            .and_then(|s| s.strip_prefix("active="))
            .ok_or(BROKEN)?
        {
            "-" => None,
            v => Some(v.parse::<usize>().map_err(|_| BROKEN)?),
        };
        let mut items = Vec::new();
        while let Some(line) = lines.next() {
            if items.len() >= MAX {
                return Err(BROKEN);
            }
            let name = line.strip_prefix("name=").ok_or(BROKEN)?;
            let fields = lines.by_ref().take(3).collect::<Vec<_>>();
            if fields.len() != 3 {
                return Err(BROKEN);
            }
            items.push(Profile::new(name, Settings::parse(&fields.join("\n"))?)?);
        }
        if active.is_some_and(|i| i >= items.len()) {
            return Err(BROKEN);
        }
        Ok(Self { items, active })
    }
    fn encode(&self) -> String {
        use std::fmt::Write;
        let mut text = format!(
            "{HEADER}\nactive={}\n",
            self.active.map_or_else(|| "-".into(), |i| i.to_string())
        );
        for Profile { name, settings: s } in &self.items {
            writeln!(
                text,
                "name={name}\nserver={}\ntoken={}\nexpiry={}",
                s.origin, s.token, s.expiry
            )
            .unwrap();
        }
        text
    }
    pub fn load() -> Outcome<Self> {
        match fs::read_to_string(path()?) {
            Ok(text) => Self::parse(&text).map_err(|_| BROKEN),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err(BROKEN),
        }
    }
    fn save(&self) -> Outcome<()> {
        let file = path()?;
        let temp = file.with_extension("new");
        fs::create_dir_all(file.parent().unwrap())
            .and_then(|_| fs::write(&temp, self.encode()))
            .and_then(|_| fs::rename(&temp, &file))
            .map_err(|_| "Could not save server settings.")
    }
    pub(super) fn current(&self) -> Outcome<&Settings> {
        self.active
            .map(|i| &self.items[i].settings)
            .ok_or(NO_CONFIG)
    }
    fn update(&mut self, index: Option<usize>, profile: Profile) -> Outcome<()> {
        if self
            .items
            .iter()
            .enumerate()
            .any(|(i, p)| Some(i) != index && p.label().eq_ignore_ascii_case(&profile.label()))
        {
            return Err("That server already exists. Edit it or choose a different name.");
        }
        if let Some(i) = index {
            self.items[i] = profile;
        } else {
            if self.items.len() >= MAX {
                return Err("Remove a server before adding another.");
            }
            self.active = Some(self.items.len());
            self.items.push(profile);
        }
        Ok(())
    }
    fn remove(&mut self, i: usize) {
        self.items.remove(i);
        self.active = self
            .active
            .filter(|&a| a != i)
            .map(|a| if a > i { a - 1 } else { a });
    }
    pub fn active(&self) -> Option<usize> {
        self.active
    }
    pub fn names(&self) -> Vec<String> {
        self.items.iter().map(Profile::label).collect()
    }
    pub fn select(&mut self, index: usize) {
        if index < self.items.len() {
            self.active = Some(index)
        }
    }
    pub fn expiry(&self) -> Option<usize> {
        let current = self.current().ok()?;
        OPTIONS
            .iter()
            .position(|(value, _)| *value == current.expiry)
    }
    pub fn set_expiry(&mut self, index: usize) {
        if let (Some(i), Some((value, _))) = (self.active, OPTIONS.get(index)) {
            self.items[i].settings.expiry = (*value).into();
        }
    }
    pub fn edit_server(&mut self, hwnd: HWND, action: ServerAction) -> Outcome<()> {
        if action == ServerAction::Remove {
            let i = self.active.ok_or(NO_CONFIG)?;
            let msg=format!("Remove {} from this PC?\n\nThe server key and uploaded images will stay on the server.",self.items[i].label());
            if unsafe {
                MessageBoxW(
                    hwnd,
                    wide(&msg).as_ptr(),
                    wide("Remove server").as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                )
            } == IDYES
            {
                self.remove(i)
            }
            return Ok(());
        }
        let edit = if action == ServerAction::Edit {
            Some(self.active.ok_or(NO_CONFIG)?)
        } else {
            None
        };
        let imported = if action == ServerAction::Import {
            let Some(settings) = import(hwnd)? else {
                return Ok(());
            };
            Some(Profile::new("", settings)?)
        } else {
            None
        };
        let initial = edit.map(|i| &self.items[i]).or(imported.as_ref());
        if let Some(profile) = super::server_dialog::edit(hwnd, initial, edit.is_some())? {
            self.update(edit, profile)?;
        }
        Ok(())
    }
    pub fn commit(&self, original: &Self) -> Outcome<()> {
        if self != original {
            if &Self::load()? != original {
                return Err("Server settings changed. Reopen Settings and try again.");
            }
            self.save()?;
            if self.current().ok().map(|s| &s.origin) != original.current().ok().map(|s| &s.origin)
            {
                LAST.take();
            }
        }
        Ok(())
    }
    pub fn open_gallery(&self, hwnd: HWND) -> Outcome<()> {
        open(hwnd, &self.current()?.origin)
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum ServerAction {
    Add,
    Import,
    Edit,
    Remove,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config(host: &str, ch: char) -> String {
        format!(
            "server=https://{host}\ntoken={}\nexpiry=week\n",
            ch.to_string().repeat(40)
        )
    }
    #[test]
    fn legacy_migration_switch_and_removal() {
        let mut list = Profiles::parse(&config("a.example", 'a')).unwrap();
        assert_eq!(list.current().unwrap().expiry, "week");
        let mut other = Settings::parse(&config("b.example", 'b')).unwrap();
        other.expiry = "day".into();
        list.update(None, Profile::new("Work", other).unwrap())
            .unwrap();
        let mut list = Profiles::parse(&list.encode()).unwrap();
        assert_eq!(list.current().unwrap().token, "b".repeat(40));
        assert_eq!(list.current().unwrap().expiry, "day");
        list.set_expiry(1);
        list.select(0);
        assert_eq!(list.expiry(), Some(3));
        list.select(1);
        assert_eq!(list.expiry(), Some(1));
        list.select(0);
        assert_eq!(list.current().unwrap().token, "a".repeat(40));
        list.remove(0);
        assert!(Profiles::parse(&list.encode()).unwrap().current().is_err());
        assert_eq!(list.items[0].name, "Work");
    }
    #[test]
    fn reject_corrupt_settings() {
        let s = config("a.example", 'a');
        assert!(Profile::new("Bad\nName", Settings::parse(&s).unwrap()).is_err());
        assert!(Profiles::parse(&format!("{HEADER}\nactive=2\nname=Test\n{s}")).is_err());
        assert!(Settings::parse(&format!("{s}name=Smuggled")).is_err());
    }
}
