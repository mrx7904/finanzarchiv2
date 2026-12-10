//! Two models in one memory: the chat's own model beside the one that reads (knowledge/decision-model.md, "Two models
//! in one memory").
//!
//! While a mail round or the intake holds the reader's model, a question to a chat's model that Ollama has not loaded
//! would make Ollama wait until the reader's model is idle, unload it, load the chat's, and load the reader's again for
//! the next document: two loads for every question, more where the intake asks between the turns of one. So in that
//! moment the reader's model answers, and the answer says in whose place.

use std::sync::Arc;

use super::{LocalModel, ModelError, Ollama};

/// The model that answers a question, and the chat's own model it answers in place of.
pub struct Answering {
    pub model: Arc<dyn LocalModel>,
    pub in_place_of: Option<String>,
}

/// The chat's own model at `OLLAMA_HOST`, none where the owner chose none.
pub fn own_model(name: Option<String>) -> Result<Option<Arc<dyn LocalModel>>, ModelError> {
    name.map(|name| Ollama::from_env(&name).map(|model| Arc::new(model) as Arc<dyn LocalModel>))
        .transpose()
}

/// Who answers now: the chat's own model where the owner chose one, unless work holds the reader's model and Ollama
/// has not loaded the chat's.
pub fn answering(reader: &Arc<dyn LocalModel>, own: Option<Arc<dyn LocalModel>>) -> Answering {
    match own {
        Some(own) if own.name() != reader.name() => {
            if reader.at_work() && !own.loaded() {
                Answering {
                    model: Arc::clone(reader),
                    in_place_of: Some(own.name()),
                }
            } else {
                Answering {
                    model: own,
                    in_place_of: None,
                }
            }
        }
        _ => Answering {
            model: Arc::clone(reader),
            in_place_of: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::ollama::{ModelError, Question};

    /// A model that plays its name, whether work holds it and whether it is loaded.
    struct Played {
        name: &'static str,
        at_work: AtomicBool,
        loaded: AtomicBool,
    }

    impl Played {
        fn new(name: &'static str) -> Arc<Self> {
            Arc::new(Self {
                name,
                at_work: AtomicBool::new(false),
                loaded: AtomicBool::new(false),
            })
        }
    }

    impl LocalModel for Played {
        fn name(&self) -> String {
            self.name.into()
        }

        fn ask(&self, _question: &Question) -> Result<String, ModelError> {
            Ok(String::new())
        }

        fn at_work(&self) -> bool {
            self.at_work.load(Ordering::SeqCst)
        }

        fn loaded(&self) -> bool {
            self.loaded.load(Ordering::SeqCst)
        }
    }

    fn who(reader: &Arc<Played>, own: Option<&Arc<Played>>) -> (String, Option<String>) {
        let reader: Arc<dyn LocalModel> = reader.clone();
        let own = own.map(|own| Arc::clone(own) as Arc<dyn LocalModel>);
        let answering = answering(&reader, own);
        (answering.model.name(), answering.in_place_of)
    }

    #[test]
    fn without_a_model_of_its_own_the_chat_asks_the_reader() {
        let reader = Played::new("liest:12b");
        assert_eq!(who(&reader, None), ("liest:12b".into(), None));
        reader.at_work.store(true, Ordering::SeqCst);
        assert_eq!(who(&reader, None), ("liest:12b".into(), None));
    }

    #[test]
    fn the_chat_asks_its_own_model_while_no_work_holds_the_reader() {
        let reader = Played::new("liest:12b");
        let own = Played::new("fragt:9b");
        assert_eq!(who(&reader, Some(&own)), ("fragt:9b".into(), None));
    }

    #[test]
    fn while_work_holds_the_reader_it_answers_in_place_of_a_chat_model_not_loaded() {
        let reader = Played::new("liest:12b");
        let own = Played::new("fragt:9b");
        reader.at_work.store(true, Ordering::SeqCst);
        assert_eq!(
            who(&reader, Some(&own)),
            ("liest:12b".into(), Some("fragt:9b".into()))
        );
        own.loaded.store(true, Ordering::SeqCst);
        assert_eq!(who(&reader, Some(&own)), ("fragt:9b".into(), None));
        reader.at_work.store(false, Ordering::SeqCst);
        own.loaded.store(false, Ordering::SeqCst);
        assert_eq!(who(&reader, Some(&own)), ("fragt:9b".into(), None));
    }

    #[test]
    fn a_chat_model_that_is_the_reader_s_is_the_reader() {
        let reader = Played::new("liest:12b");
        reader.at_work.store(true, Ordering::SeqCst);
        let same = Played::new("liest:12b");
        assert_eq!(who(&reader, Some(&same)), ("liest:12b".into(), None));
    }
}
