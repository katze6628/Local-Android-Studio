//! Plain-language explanations for people who have never programmed.
//!
//! Technical output (compiler errors, Gradle failures) is never the end result shown to the user. This module
//! translates it into short, friendly English: what is wrong, in terms of the app ("the navigation", "the Tasks
//! screen"), and what happens next or what the user can do. The technical text stays available under
//! "Technical details".
use crate::android::spec::AppSpec;
use crate::pipeline::gradle::{BuildError, Category};
use serde::Serialize;

/// The probable cause of one compiler error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Hash, PartialOrd, Ord)]
pub enum Cause {
    /// A name that does not exist (function, variable, class, import).
    UnknownName,
    /// A value of the wrong type (Int vs Long, String vs Int, …).
    WrongType,
    /// A function called with missing or unknown parameters.
    WrongArguments,
    /// A @Composable function called from a normal lambda such as onClick.
    ComposableContext,
    /// Nullable value used without a check.
    Nullability,
    /// Syntax error (missing bracket, unexpected token).
    Syntax,
    /// Something declared twice.
    Redeclaration,
    /// An experimental API used without opting in.
    Experimental,
    /// A `val` that is changed, a missing `by` delegate, etc.
    StateMisuse,
    /// Resource (string, drawable, color) that does not exist.
    MissingResource,
    Other,
}

pub fn classify(message: &str) -> Cause {
    let m = message.to_lowercase();
    if m.contains("@composable invocations can only happen") || m.contains("composable invocations") { return Cause::ComposableContext; }
    if m.contains("unresolved reference") || m.contains("cannot find symbol") || m.contains("unresolved import") { return Cause::UnknownName; }
    if m.contains("type mismatch") || m.contains("inferred type is") || m.contains("argument type mismatch") || m.contains("return type mismatch") { return Cause::WrongType; }
    if m.contains("no value passed for parameter") || m.contains("none of the following") || m.contains("cannot find a parameter")
        || m.contains("too many arguments") || m.contains("no parameter with name") || m.contains("named arguments") { return Cause::WrongArguments; }
    if m.contains("only safe (?.)") || m.contains("nullable receiver") || m.contains("smart cast to") || m.contains("on a nullable") { return Cause::Nullability; }
    if m.contains("expecting") || m.contains("unexpected tokens") || m.contains("syntax error") || m.contains("unclosed comment") || m.contains("missing '}") { return Cause::Syntax; }
    if m.contains("conflicting declarations") || m.contains("redeclaration") || m.contains("conflicting overloads") { return Cause::Redeclaration; }
    if m.contains("opt-in") || m.contains("optin") || m.contains("experimental") { return Cause::Experimental; }
    if m.contains("val cannot be reassigned") || m.contains("property delegate must have") || m.contains("getvalue") || m.contains("setvalue") { return Cause::StateMisuse; }
    if m.contains("resource") && (m.contains("not found") || m.contains("doesn't exist")) { return Cause::MissingResource; }
    Cause::Other
}

/// Instruction for the model, specific to the cause (used by the repair loop).
pub fn repair_hint(c: Cause) -> &'static str {
    match c {
        Cause::UnknownName => "A name does not exist. Use only names from the CONTRACT (Routes.*, AppData.*, the shared components, Formatters) and standard Compose/Material 3 functions. Do not invent helpers; if you need one, define it as a private function in this file.",
        Cause::WrongType => "A value has the wrong type. Ids and dates are Long (use 0L, -1L, toLong()), counts in Text need toString(), numbers typed by the user are String until parsed with toIntOrNull()/toDoubleOrNull().",
        Cause::WrongArguments => "A function is called with wrong parameters. Check the exact parameter names and order in the CONTRACT (for example AppCard(modifier, onClick) { }, StatCard(label, value, modifier, icon), AppScreen(title, nav, showBack) { padding -> }).",
        Cause::ComposableContext => "A @Composable function is called from a non-composable lambda (onClick, LaunchedEffect body, a normal function). Change state in the lambda instead (e.g. showDialog = true) and draw the composable based on that state.",
        Cause::Nullability => "A nullable value is used directly. Use ?.let { }, ?: default or an if (x != null) check; never use !!.",
        Cause::Syntax => "The code has a syntax error (missing or extra bracket, parenthesis or comma). Return a complete, well-formed file.",
        Cause::Redeclaration => "Something is declared twice. Remove the duplicate; do not redefine classes or components that the project already has.",
        Cause::Experimental => "An experimental API is used. Keep @OptIn(ExperimentalMaterial3Api::class) on the screen function or use a stable alternative.",
        Cause::StateMisuse => "State is used wrongly. Use `var x by remember { mutableStateOf(...) }` for local state and `val list by AppData.<repo>.items.collectAsState()` for data.",
        Cause::MissingResource => "A resource does not exist. Do not use R.string/R.drawable; write texts directly and use Icons.Filled.* for icons.",
        Cause::Other => "Fix the root cause of the error while keeping all existing functionality.",
    }
}

fn cause_phrase(c: Cause) -> &'static str {
    match c {
        Cause::UnknownName => "uses something that doesn't exist",
        Cause::WrongType => "mixes up two kinds of values",
        Cause::WrongArguments => "uses a building block in the wrong way",
        Cause::ComposableContext => "tries to draw something at the wrong moment",
        Cause::Nullability => "doesn't handle a missing value",
        Cause::Syntax => "contains a typing mistake in the code",
        Cause::Redeclaration => "defines something twice",
        Cause::Experimental => "uses a feature that needs to be switched on first",
        Cause::StateMisuse => "keeps track of its data in the wrong way",
        Cause::MissingResource => "refers to a text or picture that doesn't exist",
        Cause::Other => "contains a mistake",
    }
}

/// Which part of the app a project file belongs to, in plain words.
pub fn area(file: &str, spec: Option<&AppSpec>) -> String {
    let name = file.rsplit('/').next().unwrap_or(file);
    if let Some(id) = name.strip_suffix("Screen.kt") {
        let title = spec.and_then(|s| s.screen(id)).map(|s| s.title.clone()).unwrap_or_else(|| crate::android::spec::humanize(id));
        return format!("the “{title}” screen");
    }
    if file.contains("/navigation/") { return "the navigation".into(); }
    if file.contains("/data/") { return "the part that saves your data".into(); }
    if file.contains("/ui/theme/") { return "the colors and styling".into(); }
    if file.contains("/ui/components/") { return "the shared buttons and cards".into(); }
    if file.ends_with(".gradle.kts") || file.ends_with(".properties") { return "the build settings".into(); }
    if file.ends_with("AndroidManifest.xml") { return "the app's description for Android (manifest)".into(); }
    if file.contains("/res/") { return "the app's resources (texts, icons)".into(); }
    if name == "MainActivity.kt" { return "the app's start-up code".into(); }
    "a file of the app".into()
}

/// One sentence per affected part of the app, e.g.
/// "The “Tasks” screen uses something that doesn't exist. I'm trying to fix it automatically."
pub fn plain_errors(errors: &[BuildError], spec: Option<&AppSpec>, will_retry: bool) -> Vec<String> {
    let mut by_area: Vec<(String, Cause)> = vec![];
    for e in errors {
        let a = e.file.as_deref().map(|f| area(f, spec)).unwrap_or_else(|| "the app".into());
        if !by_area.iter().any(|(x, _)| x == &a) { by_area.push((a, classify(&e.message))); }
    }
    let tail = if will_retry { " I'm trying to fix it automatically." } else { "" };
    by_area.into_iter().map(|(a, c)| format!("{} {}.{tail}", capitalize(&a), cause_phrase(c))).collect()
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() }
}

#[derive(Debug, Clone, Serialize)]
pub struct Plain {
    pub title: String,
    pub explanation: String,
    pub what_you_can_do: Vec<String>,
}

/// Explanation of a failed build by category, for the result screen.
pub fn plain_failure(cat: Option<&Category>, attempts: u32, errors: &[BuildError], spec: Option<&AppSpec>, timed_out: bool) -> Plain {
    if timed_out {
        return Plain { title: "Building took too long".into(),
            explanation: "Building the app took more than 45 minutes and was stopped. This usually means the computer is very busy or the internet connection is very slow during the first build.".into(),
            what_you_can_do: vec!["Close other programs and press “Try again”.".into(), "Make sure the internet connection works (the first build downloads Android components).".into()] };
    }
    match cat {
        Some(Category::Network) => Plain { title: "Android components could not be downloaded".into(),
            explanation: "The first build of an app downloads Android building blocks from the internet (Google and Maven Central). That download failed, so no app could be built. Your app design is safe.".into(),
            what_you_can_do: vec!["Check that the computer is connected to the internet, then press “Try again”.".into(),
                "After one successful build the components are stored and later builds also work offline.".into()] },
        Some(Category::Sdk) => Plain { title: "The Android tools are not complete".into(),
            explanation: "Some of Google's Android tools that are needed to build apps are missing or their licence has not been accepted.".into(),
            what_you_can_do: vec!["Open a terminal and run ./setup-check.sh in the Local Android Studio folder; it shows exactly what is missing.".into(),
                "Or run ./install.sh again — it only installs what is missing.".into()] },
        Some(Category::Jdk) => Plain { title: "Java is not set up correctly".into(),
            explanation: "Android apps are built with Java (OpenJDK). The installed Java version cannot be used.".into(),
            what_you_can_do: vec!["Run ./install.sh again, or choose a Java folder under Settings › Android.".into()] },
        Some(Category::Memory) => Plain { title: "The computer ran out of memory".into(),
            explanation: "Building the app needed more working memory (RAM) than was free, probably because the AI model also uses a lot of memory.".into(),
            what_you_can_do: vec!["Close other programs and press “Try again”.".into(), "Or choose a smaller AI model under AI Models.".into()] },
        Some(Category::Code) => {
            let parts = plain_errors(errors, spec, false);
            Plain { title: "The app could not be finished".into(),
                explanation: format!("I tried {attempts} time{} to build the app and fixed problems in between, but some mistakes remain:\n• {}",
                    if attempts == 1 { "" } else { "s" }, parts.join("\n• ")),
                what_you_can_do: vec![
                    "Press “Try again”: the AI gets another chance to repair the remaining mistakes.".into(),
                    "Or describe the problem part in simpler words in the assistant (for example “make the statistics screen simpler”).".into(),
                    "A larger AI model (AI Models) makes far fewer mistakes.".into(),
                ] }
        }
        _ => Plain { title: "The app could not be built".into(),
            explanation: "Something went wrong while building the app. It does not look like a mistake in the app itself.".into(),
            what_you_can_do: vec!["Press “Try again”.".into(), "If it keeps failing, run ./setup-check.sh to check the tools.".into()] },
    }
}

/// Plain sentence for a stage update.
pub fn plain_stage(stage: &str, status: &str) -> Option<&'static str> {
    Some(match (stage, status) {
        ("analysis", "running") => "Reading your description and working out what the app needs…",
        ("analysis", "ok") => "I understand what you want.",
        ("specification", "running") => "Writing down the plan: screens, data and features…",
        ("specification", "ok") => "The plan for your app is ready.",
        ("design", "running") => "Choosing colors, shapes and layout…",
        ("design", "ok") => "The design is ready.",
        ("project", "running") => "Setting up the Android project…",
        ("project", "ok") => "The project is set up.",
        ("implementation", "running") => "Writing the screens of your app…",
        ("implementation", "ok") => "All screens are written.",
        ("implementation", "skipped") => "Using the ready-made screens of the template.",
        ("validation", "running") => "Checking the code for mistakes before building…",
        ("validation", "ok") => "The project passed the checks.",
        ("validation", "warning") => "The checks found a few things to look at; continuing.",
        ("build", "running") => "Building the app (this can take a few minutes the first time)…",
        ("build", "ok") => "The app was built.",
        ("build", "failed") => "Building didn't work yet.",
        ("fix", "running") => "Repairing the mistakes…",
        ("fix", "ok") => "Repairs done — building again.",
        ("fix", "failed") => "I couldn't repair the remaining mistakes automatically.",
        ("apk", "running") => "Checking that the app file is a real, installable Android app…",
        ("apk", "ok") => "The app file is valid and installable.",
        ("apk", "failed") => "The app file did not pass the checks.",
        ("delivery", "running") => "Putting the app where you can find it…",
        ("delivery", "ok") => "Your app is ready to download.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_errors() {
        assert_eq!(classify("Unresolved reference 'rememberNavController'."), Cause::UnknownName);
        assert_eq!(classify("Type mismatch: inferred type is Int but Long was expected"), Cause::WrongType);
        assert_eq!(classify("@Composable invocations can only happen from the context of a @Composable function"), Cause::ComposableContext);
        assert_eq!(classify("No value passed for parameter 'onDismiss'."), Cause::WrongArguments);
        assert_eq!(classify("Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver"), Cause::Nullability);
        assert_eq!(classify("Expecting '}'"), Cause::Syntax);
        assert_eq!(classify("something odd"), Cause::Other);
    }

    #[test]
    fn plain_text_has_no_jargon() {
        let errs = vec![
            BuildError { file: Some("app/src/main/java/a/b/navigation/Navigation.kt".into()), line: Some(3), column: None, message: "Unresolved reference 'rememberNavController'.".into() },
            BuildError { file: Some("app/src/main/java/a/b/ui/screens/TasksScreen.kt".into()), line: Some(9), column: None, message: "Type mismatch".into() },
        ];
        let p = plain_errors(&errs, None, true);
        assert_eq!(p[0], "The navigation uses something that doesn't exist. I'm trying to fix it automatically.");
        assert!(p[1].starts_with("The “Tasks” screen mixes up two kinds of values."));
        for line in &p {
            assert!(!line.contains("Unresolved") && !line.contains(".kt") && !line.contains("reference"));
        }
        let f = plain_failure(Some(&Category::Network), 1, &[], None, false);
        assert!(f.explanation.contains("internet"));
    }
}
