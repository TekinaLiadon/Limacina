use super::{
    game_tooltip, game_usernames, get_launcher_name, menu_status_label, store_add_game,
    store_remove_game,
};

static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn reset_users() {
    super::GAME_USERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
}

#[test]
fn sessions_add_remove_and_dedupe() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_users();

    assert!(game_usernames().is_empty());

    store_add_game("  Steve  ");
    store_add_game("Steve");
    assert_eq!(
        game_usernames(),
        vec!["Steve".to_string()],
        "повторный ник не дублируется, пробелы срезаются"
    );

    store_add_game("Alex");
    assert_eq!(
        game_usernames(),
        vec!["Steve".to_string(), "Alex".to_string()]
    );

    store_remove_game("Steve");
    assert_eq!(
        game_usernames(),
        vec!["Alex".to_string()],
        "выход одной игры не трогает другую"
    );

    store_remove_game("Alex");
    assert!(game_usernames().is_empty());

    store_add_game("   ");
    assert!(
        game_usernames().is_empty(),
        "пустой ник не считается запущенной игрой"
    );
}

#[test]
fn labels_reflect_single_and_multiple_sessions() {
    let name = get_launcher_name();
    assert_eq!(game_tooltip(&[]), name);
    assert_eq!(menu_status_label(&[]), None);

    let single = vec!["Steve".to_string()];
    assert_eq!(
        game_tooltip(&single),
        format!("{name}, игра запущена (Steve)")
    );
    assert_eq!(
        menu_status_label(&single),
        Some("Игра запущена: Steve".to_string())
    );

    let many = vec!["Steve".to_string(), "Alex".to_string()];
    assert_eq!(
        game_tooltip(&many),
        format!("{name}, игры запущены (2): Steve, Alex")
    );
    assert_eq!(
        menu_status_label(&many),
        Some("Игры запущены (2): Steve, Alex".to_string())
    );
}
