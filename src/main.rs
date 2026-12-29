#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(all(windows, not(target_arch = "x86_64")))]
compile_error!("YaoPlay requires Windows x64");

mod console;
mod discovery;
mod language;
#[cfg(windows)]
mod windows;

use console::{Console, Profile, State};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{env, net::Ipv4Addr, path::Path, process::Command, sync::mpsc, thread};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Theme, WindowBuilder},
};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum Request {
    Load,
    Language {
        language: String,
    },
    Save {
        profile: Profile,
    },
    Scan,
    Pair {
        ip: Ipv4Addr,
        ps5: bool,
        account: String,
        pin: String,
    },
    Forget {
        id: String,
    },
    Wake {
        id: String,
    },
    Play {
        id: String,
    },
}

fn handle(path: &Path, request: Request) -> Result<Value, String> {
    if matches!(request, Request::Scan) {
        return discovery::scan(None)
            .map(|hosts| json!(hosts))
            .map_err(|_| "搜索失败，请检查本地网络权限。".into());
    }
    let mut state = State::load(path)?;
    let mut keys = None;
    match request {
        Request::Load => return Ok(json!(state)),
        Request::Scan => unreachable!(),
        Request::Language { language } => {
            if !language::LANGUAGES.contains(&language.as_str()) {
                return Err("请检查输入的主机地址和串流参数。".into());
            }
            state.language = Some(language);
        }
        Request::Save { profile } => {
            profile.validate()?;
            state.profile = profile;
        }
        Request::Pair {
            ip,
            ps5,
            account,
            pin,
        } => {
            let (paired, secret) = Console::pair(ip, ps5, &account, &pin)?;
            keys = Some(secret);
            state.consoles.retain(|host| host.id != paired.id);
            state.consoles.insert(0, paired);
        }
        Request::Forget { id } => {
            state.find(&id)?;
            state.consoles.retain(|host| host.id != id);
            state.save(path, None)?;
            let mut reply = json!(state);
            if Console::forget(&id).is_err() {
                reply["warning"] = json!("配对记录已移除，但无法清理系统凭据。");
            }
            return Ok(reply);
        }
        Request::Wake { id } => {
            state.find(&id)?.wake()?;
            return Ok(Value::Null);
        }
        Request::Play { id } => {
            state.find(&id)?;
            // The SDL child shares no credentials on the command line.
            let output = Command::new(env::current_exe().map_err(|e| e.to_string())?)
                .args(["--play", &id])
                .stderr(std::process::Stdio::null())
                .output()
                .map_err(|_| "播放器启动失败")?;
            if !output.status.success() {
                let message = String::from_utf8_lossy(&output.stdout);
                return Err(message
                    .lines()
                    .find_map(|s| s.strip_prefix("YaoPlay: "))
                    .unwrap_or("播放器异常退出。")
                    .into());
            }
            return Ok(Value::Null);
        }
    }
    state.save(path, keys.as_ref())?;
    Ok(json!(state))
}

#[cfg(target_os = "macos")]
fn install_menu(words: &std::collections::HashMap<String, String>) {
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::NSString;

    let text = |key: &str| NSString::from_str(words.get(key).map_or(key, String::as_str));
    let mtm = MainThreadMarker::new().unwrap();
    let bar = NSMenu::new(mtm);
    let add = |title: &str| {
        let menu = NSMenu::new(mtm);
        menu.setTitle(&text(title));
        let item = NSMenuItem::new(mtm);
        item.setSubmenu(Some(&menu));
        bar.addItem(&item);
        menu
    };
    let app = add("遥映");
    let edit = add("编辑");
    for (menu, title, action, key) in [
        (&app, "隐藏遥映", sel!(hide:), "h"),
        (&app, "关闭窗口", sel!(performClose:), "w"),
        (&app, "退出遥映", sel!(terminate:), "q"),
        (&edit, "撤销", sel!(undo:), "z"),
        (&edit, "剪切", sel!(cut:), "x"),
        (&edit, "复制", sel!(copy:), "c"),
        (&edit, "粘贴", sel!(paste:), "v"),
        (&edit, "全选", sel!(selectAll:), "a"),
    ] {
        // Standard AppKit actions are delivered to the first responder.
        unsafe {
            menu.addItemWithTitle_action_keyEquivalent(
                &text(title),
                Some(action),
                &NSString::from_str(key),
            );
        }
    }
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = cfg!(windows) && env::var("YAOPLAY_SMOKE_TEST").as_deref() == Ok("1");
    #[cfg(target_os = "macos")]
    let path = env::home_dir()
        .ok_or("找不到用户主目录")?
        .join("Library/Application Support/YaoPlay/state.json");
    #[cfg(windows)]
    let path = {
        if !windows::supported() {
            if !smoke {
                windows::alert(
                    "YaoPlay 需要 Windows 10 或更高版本。\nYaoPlay requires Windows 10 or later.",
                );
            }
            return Err("Unsupported Windows version".into());
        }
        let root = if smoke {
            env::temp_dir().join(format!("yaoplay-smoke-{}", std::process::id()))
        } else {
            std::path::PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("找不到用户主目录")?)
                .join("YaoPlay")
        };
        root.join("state.json")
    };
    let mut args = env::args().skip(1);
    if args.next().as_deref() == Some("--play") {
        let id = args.next().ok_or("需指定主机")?;
        if let Err(error) = State::load(&path).and_then(|s| {
            language::init_player(s.language.as_deref().unwrap_or("zh-CN"));
            s.find(&id)?.play(&s.profile)
        }) {
            println!("YaoPlay: {error}");
            std::process::exit(1);
        }
        return Ok(());
    }

    #[cfg(windows)]
    let mut context = wry::WebContext::new(Some(path.with_file_name("WebView2")));
    let events = EventLoopBuilder::<Value>::with_user_event().build();
    let proxy = events.create_proxy();
    let (tx, rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        for body in rx {
            let Ok((serial, payload)) = serde_json::from_str::<(u32, Value)>(&body) else {
                continue;
            };
            let result = serde_json::from_value(payload)
                .map_err(|_| "请检查输入的主机地址和串流参数。".to_owned())
                .and_then(|action| {
                    if smoke {
                        return match action {
                            Request::Load => Ok(json!(State::default())),
                            _ => Err("Expected initial load".into()),
                        };
                    }
                    handle(&path, action)
                });
            if proxy.send_event(json!([serial, result])).is_err() {
                break;
            }
        }
    });

    let builder = WindowBuilder::new();
    #[cfg(target_os = "macos")]
    let builder = {
        use tao::platform::macos::WindowBuilderExtMacOS;
        builder
            .with_title_hidden(true)
            .with_titlebar_transparent(true)
    };
    let window = builder
        .with_title("遥映 YaoPlay")
        .with_theme(Some(Theme::Dark))
        .with_background_color((21, 22, 27, 255))
        .with_inner_size(LogicalSize::new(1040, 680))
        .with_min_inner_size(LogicalSize::new(760, 560))
        .build(&events)?;
    let mut language = "zh-CN".to_owned();
    #[cfg(target_os = "macos")]
    install_menu(&Default::default());
    let html = include_str!("../ui/index.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("<!--ART-->", include_str!("../ui/art.svg"))
        .replace("/*SCRIPT*/", include_str!("../ui/app.js"))
        .replace("/*VERSION*/", env!("CARGO_PKG_VERSION"));
    #[cfg(target_os = "macos")]
    let builder = wry::WebViewBuilder::new().with_navigation_handler(|url| url == "about:blank");
    #[cfg(windows)]
    let builder = {
        // WebView2 can report NavigateToString as a data URI before committing about:blank.
        let initial = std::cell::Cell::new(true);
        wry::WebViewBuilder::new_with_web_context(&mut context).with_navigation_handler(
            move |url| {
                initial.replace(false)
                    && (url == "about:blank" || url.starts_with("data:text/html;"))
            },
        )
    };
    let webview = builder
        .with_incognito(true)
        .with_background_color((21, 22, 27, 255))
        .with_html(html)
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_ipc_handler(move |req| {
            let _ = tx.send(req.into_body());
        })
        .build(&window);
    #[cfg(windows)]
    if let Err(e) = &webview
        && !smoke
    {
        windows::alert(&format!(
            "无法启动界面，请安装或更新 Microsoft Edge WebView2 Runtime。\nInstall or update Microsoft Edge WebView2 Runtime.\n{e}"
        ));
    }
    let webview = webview?;

    events.run(move |event, _, control| {
        *control = ControlFlow::Wait;
        match event {
            Event::UserEvent(reply) => {
                if smoke {
                    *control = ControlFlow::ExitWithCode(i32::from(reply[1]["Ok"].is_null()));
                    return;
                }
                if let Some(code) = reply[1]["Ok"]["language"].as_str()
                    && code != language
                    && language::LANGUAGES.contains(&code)
                {
                    let words = language::translations(code, false);
                    #[cfg(target_os = "macos")]
                    install_menu(&words);
                    window.set_title(
                        words
                            .get("遥映 YaoPlay")
                            .map_or("遥映 YaoPlay", String::as_str),
                    );
                    let script = format!("window.localize('{code}', {})", json!(words));
                    if webview.evaluate_script(&script).is_ok() {
                        language = code.to_owned();
                    }
                }
                if let Err(e) = webview.evaluate_script(&format!("window.receive(...{reply})")) {
                    eprintln!("界面通信失败，{e}");
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control = ControlFlow::ExitWithCode(i32::from(smoke)),
            _ => (),
        }
    })
}
