use app_core::AlbumId;

/// Which page the content area currently shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Route {
    #[default]
    Home,
    Search,
    Collection,
    Album(AlbumId),
}

#[derive(Debug, Clone, PartialEq)]
pub enum NavAction {
    GoHome,
    GoSearch,
    GoCollection,
    OpenAlbum(AlbumId),
}

/// Pure navigation state machine: current route + an action -> next route.
pub fn reduce(_route: &Route, action: NavAction) -> Route {
    match action {
        NavAction::GoHome => Route::Home,
        NavAction::GoSearch => Route::Search,
        NavAction::GoCollection => Route::Collection,
        NavAction::OpenAlbum(id) => Route::Album(id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_route_is_home() {
        assert_eq!(Route::default(), Route::Home);
    }

    #[test]
    fn each_action_lands_on_its_route_regardless_of_starting_point() {
        let starts = [
            Route::Home,
            Route::Search,
            Route::Collection,
            Route::Album(AlbumId::new("x")),
        ];
        for start in starts {
            assert_eq!(reduce(&start, NavAction::GoHome), Route::Home);
            assert_eq!(reduce(&start, NavAction::GoSearch), Route::Search);
            assert_eq!(reduce(&start, NavAction::GoCollection), Route::Collection);
        }
    }

    #[test]
    fn open_album_carries_the_album_id() {
        let id = AlbumId::new("album-amber-static");
        assert_eq!(
            reduce(&Route::Home, NavAction::OpenAlbum(id.clone())),
            Route::Album(id)
        );
    }
}
