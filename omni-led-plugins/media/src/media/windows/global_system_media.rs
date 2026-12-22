use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::sync::mpsc::Sender;
use tokio::time::MissedTickBehavior::Skip;
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::{
        CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager, MediaPropertiesChangedEventArgs,
        PlaybackInfoChangedEventArgs, SessionsChangedEventArgs, TimelinePropertiesChangedEventArgs,
    },
    core::Ref,
};

type MediaEventData = GlobalSystemMediaTransportControlsSession;
type MediaEventOptionalData = Option<GlobalSystemMediaTransportControlsSession>;

pub enum Message {
    SessionAdded(MediaEventData),
    SessionRemoved(MediaEventData),
    CurrentSessionChanged(MediaEventOptionalData),
    PlaybackInfoChanged(MediaEventData),
    MediaPropertiesChanged(MediaEventData),
    TimelinePropertiesChanged(MediaEventData),
    Tick,
}

pub struct GlobalSystemMedia;

impl GlobalSystemMedia {
    pub async fn init(tx: Sender<Message>) {
        let handle = Handle::current();
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .unwrap()
            .await
            .unwrap();
        let sessions = manager.GetSessions().unwrap();

        let sessions = HashMap::from_iter(sessions.into_iter().map(|session| {
            (
                session.SourceAppUserModelId().unwrap().to_string_lossy(),
                session,
            )
        }));

        for (_, session) in sessions.iter() {
            tx.send(Message::SessionAdded(session.clone()))
                .await
                .unwrap();

            Self::register_session_handlers(&session, &tx, handle.clone());
        }

        match manager.GetCurrentSession() {
            Ok(session) => {
                tx.send(Message::CurrentSessionChanged(Some(session)))
                    .await
                    .unwrap();
            }
            Err(err) => {
                // Error code will be OK if there are no media sessions started,
                // but otherwise the query succeeded
                if err.code().is_err() {
                    panic!("{err}");
                }
            }
        }

        let sessions = Arc::new(Mutex::new(sessions));
        Self::register_global_handlers(tx.clone(), handle, &manager, &sessions);

        tokio::task::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(500));
            interval.set_missed_tick_behavior(Skip);
            loop {
                interval.tick().await;
                _ = tx.send(Message::Tick).await;
            }
        });
    }

    fn register_global_handlers(
        tx: Sender<Message>,
        handle: Handle,
        manager: &GlobalSystemMediaTransportControlsSessionManager,
        sessions: &Arc<Mutex<HashMap<String, GlobalSystemMediaTransportControlsSession>>>,
    ) {
        manager
            .CurrentSessionChanged(&TypedEventHandler::new({
                let manager = manager.clone();
                let tx = tx.clone();
                let handle = handle.clone();
                move |_manager: Ref<'_, GlobalSystemMediaTransportControlsSessionManager>,
                      _args: Ref<'_, CurrentSessionChangedEventArgs>| {
                    let session = match manager.GetCurrentSession() {
                        Ok(session) => Some(session),
                        Err(_) => None,
                    };
                    let tx = tx.clone();
                    handle.spawn(async move {
                        tx.send(Message::CurrentSessionChanged(session.clone()))
                            .await
                            .unwrap();
                    });
                    Ok(())
                }
            }))
            .unwrap();

        manager
            .SessionsChanged(&TypedEventHandler::new({
                let manager = manager.clone();
                let sessions = Arc::clone(&sessions);
                let tx = tx.clone();
                let handle = handle.clone();
                move |_manager: Ref<'_, GlobalSystemMediaTransportControlsSessionManager>,
                      _args: Ref<'_, SessionsChangedEventArgs>| {
                    let mut sessions = sessions.lock().unwrap();

                    let incoming_sessions = manager.GetSessions()?;
                    let incoming_sessions =
                        HashMap::<String, GlobalSystemMediaTransportControlsSession>::from_iter(
                            incoming_sessions.into_iter().map(|session| {
                                (
                                    session.SourceAppUserModelId().unwrap().to_string_lossy(),
                                    session,
                                )
                            }),
                        );

                    let to_remove: Vec<_> = sessions
                        .iter()
                        .filter_map(|(name, _)| match incoming_sessions.contains_key(name) {
                            true => None,
                            false => Some(name.clone()),
                        })
                        .collect();

                    for name in to_remove {
                        let session = sessions.remove(&name);
                        match session {
                            Some(session) => {
                                let tx = tx.clone();
                                handle.spawn(async move {
                                    tx.send(Message::SessionRemoved(session.clone()))
                                        .await
                                        .unwrap();
                                });
                            }
                            None => {}
                        }
                    }

                    let new_sessions: Vec<_> = incoming_sessions
                        .into_iter()
                        .filter(|(name, _)| !sessions.contains_key(name))
                        .collect();

                    for (name, session) in new_sessions {
                        Self::register_session_handlers(&session, &tx, handle.clone());

                        let tx = tx.clone();
                        handle.spawn({
                            let session = session.clone();
                            async move {
                                tx.send(Message::SessionAdded(session)).await.unwrap();
                            }
                        });

                        sessions.insert(name, session);
                    }

                    Ok(())
                }
            }))
            .unwrap();
    }

    fn register_session_handlers(
        session: &GlobalSystemMediaTransportControlsSession,
        tx: &Sender<Message>,
        handle: Handle,
    ) {
        session
            .PlaybackInfoChanged(&TypedEventHandler::new({
                let session = session.clone();
                let handle = handle.clone();
                let tx = tx.clone();
                move |_session: Ref<'_, GlobalSystemMediaTransportControlsSession>,
                      _args: Ref<'_, PlaybackInfoChangedEventArgs>| {
                    let session = session.clone();
                    let tx = tx.clone();
                    handle.spawn(async move {
                        tx.send(Message::PlaybackInfoChanged(session.clone()))
                            .await
                            .unwrap();
                    });

                    Ok(())
                }
            }))
            .unwrap();

        session
            .MediaPropertiesChanged(&TypedEventHandler::new({
                let session = session.clone();
                let handle = handle.clone();
                let tx = tx.clone();
                move |_session: Ref<'_, GlobalSystemMediaTransportControlsSession>,
                      _args: Ref<'_, MediaPropertiesChangedEventArgs>| {
                    let session = session.clone();
                    let tx = tx.clone();
                    handle.spawn(async move {
                        tx.send(Message::MediaPropertiesChanged(session.clone()))
                            .await
                            .unwrap();
                    });
                    Ok(())
                }
            }))
            .unwrap();

        session
            .TimelinePropertiesChanged(&TypedEventHandler::new({
                let session = session.clone();
                let handle = handle.clone();
                let tx = tx.clone();
                move |_session: Ref<'_, GlobalSystemMediaTransportControlsSession>,
                      _args: Ref<'_, TimelinePropertiesChangedEventArgs>| {
                    let session = session.clone();
                    let tx = tx.clone();
                    handle.spawn(async move {
                        tx.send(Message::TimelinePropertiesChanged(session.clone()))
                            .await
                            .unwrap();
                    });
                    Ok(())
                }
            }))
            .unwrap();
    }
}
