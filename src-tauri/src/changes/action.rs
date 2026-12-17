//! What a change of the log was: a closed set, stored by its code, named in German for "Warum?".

use Reach::{ByRule, Outside, Removal, Rows};

/// One action of the owner or of the app that changes the archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Undo,
    FollowParty,
    RenameParty,
    SetPartyCategory,
    MergeParties,
    SplitSpelling,
    UndoPartyChange,
    AddCategory,
    RenameCategory,
    RemoveCategory,
    ChooseCategory,
    LinkToBooking,
    UndoLink,
    SetNeedsNoDocument,
    UndoMove,
    MarkPaidBy,
    UndoPaidBy,
    MarkPaidOutside,
    UndoPaidOutside,
    SetNameTemplate,
    RenameDocument,
    CorrectValue,
    UndoCorrection,
    ChangeKind,
    ChangeKinds,
    AssignOrderInvoice,
    SetOrderNeedsInvoice,
    AssignTax,
    UnassignTax,
    SaveTaxRule,
    RemoveTaxRule,
    SetTaxProfile,
    AddHandBooking,
    ChangeHandBooking,
    RemoveHandBooking,
    UndoHandChange,
    MoveToHandAccount,
    CreateHandAccount,
    RemoveHandAccount,
    RenameAccount,
    SetAccountKind,
    SetOpeningBalance,
    SetDepotValue,
    ChangeDepotValue,
    RemoveDepotValue,
    DeclineDepotDeposit,
    AskDepotDepositAgain,
    NotRecurring,
    DismissHint,
    UndismissHint,
    AnswerQuestion,
    UndoFiling,
    DeleteDocument,
    DeleteDocuments,
    DeleteDuplicate,
    EmptyTrash,
    AddFolder,
    RemoveFolder,
    MoveInbox,
    SetDownloads,
    AddMailbox,
    RemoveMailbox,
    RecheckDownloads,
    ReadDocument,
    NoteFiles,
    CatchUp,
}

/// How far the effect of an action reaches, which decides whether its rows can take it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// Only rows of the archive, and the rows are enough to take it back.
    Rows,
    /// Only rows of the archive, but it is a removal the owner makes knowingly and is not offered back.
    Removal,
    /// Also files, folders or the credential store, which no row of the log restores.
    Outside,
    /// Made by a rule of the app in the background, never by the owner. The rule would make it again, so its rows
    /// are not kept and it is not offered back.
    ByRule,
}

struct Entry {
    action: Action,
    code: &'static str,
    label: &'static str,
    reach: Reach,
}

const fn entry(action: Action, code: &'static str, label: &'static str, reach: Reach) -> Entry {
    Entry {
        action,
        code,
        label,
        reach,
    }
}

/// In the order of [`Action`], so an action finds its entry by its place.
const ACTIONS: &[Entry] = &[
    entry(Action::Undo, "undo", "Rückgängig", Rows),
    entry(
        Action::FollowParty,
        "booking.follow-party",
        "Kategorie wie der Partner",
        Rows,
    ),
    entry(Action::RenameParty, "party.name", "Name des Partners", Rows),
    entry(
        Action::SetPartyCategory,
        "party.category",
        "Kategorie des Partners",
        Rows,
    ),
    entry(
        Action::MergeParties,
        "party.merge",
        "Partner zusammengeführt",
        Rows,
    ),
    entry(
        Action::SplitSpelling,
        "party.split",
        "Schreibweise abgetrennt",
        Rows,
    ),
    entry(
        Action::UndoPartyChange,
        "party.undo",
        "Änderung am Partner zurückgenommen",
        Rows,
    ),
    entry(
        Action::AddCategory,
        "category.add",
        "Kategorie angelegt",
        Rows,
    ),
    entry(
        Action::RenameCategory,
        "category.name",
        "Name der Kategorie",
        Rows,
    ),
    entry(
        Action::RemoveCategory,
        "category.remove",
        "Kategorie entfernt",
        Rows,
    ),
    entry(
        Action::ChooseCategory,
        "booking.category",
        "Kategorie gewählt",
        Rows,
    ),
    entry(Action::LinkToBooking, "link.add", "Beleg verknüpft", Rows),
    entry(Action::UndoLink, "link.undo", "Verknüpfung gelöst", Rows),
    entry(
        Action::SetNeedsNoDocument,
        "booking.needs-no-document",
        "Braucht keinen Beleg",
        Rows,
    ),
    entry(Action::UndoMove, "move.undo", "Keine Umbuchung", Rows),
    entry(
        Action::MarkPaidBy,
        "paid-by.mark",
        "Von jemand anderem bezahlt",
        Rows,
    ),
    entry(
        Action::UndoPaidBy,
        "paid-by.undo",
        "Bezahlt von jemand anderem zurückgenommen",
        Rows,
    ),
    entry(
        Action::MarkPaidOutside,
        "paid-outside.mark",
        "Von einem anderen Konto bezahlt",
        Rows,
    ),
    entry(
        Action::UndoPaidOutside,
        "paid-outside.undo",
        "Anderes Konto zurückgenommen",
        Rows,
    ),
    entry(
        Action::SetNameTemplate,
        "name.template",
        "Vorlage für Namen",
        Rows,
    ),
    entry(
        Action::RenameDocument,
        "document.name",
        "Name des Dokuments",
        Rows,
    ),
    entry(
        Action::CorrectValue,
        "document.value",
        "Wert korrigiert",
        Rows,
    ),
    entry(
        Action::UndoCorrection,
        "document.value-undo",
        "Korrektur zurückgenommen",
        Rows,
    ),
    entry(Action::ChangeKind, "document.kind", "Art geändert", Rows),
    entry(
        Action::ChangeKinds,
        "documents.kind",
        "Art mehrerer Dokumente geändert",
        Rows,
    ),
    entry(
        Action::AssignOrderInvoice,
        "order.invoice",
        "Rechnung der Bestellung",
        Rows,
    ),
    entry(
        Action::SetOrderNeedsInvoice,
        "order.needs-invoice",
        "Bestellung braucht Rechnung",
        Rows,
    ),
    entry(
        Action::AssignTax,
        "tax.assign",
        "Steuerlich zugeordnet",
        Rows,
    ),
    entry(
        Action::UnassignTax,
        "tax.unassign",
        "Steuerliche Zuordnung gelöst",
        Rows,
    ),
    entry(
        Action::SaveTaxRule,
        "tax.rule",
        "Steuerregel gespeichert",
        Rows,
    ),
    entry(
        Action::RemoveTaxRule,
        "tax.rule-remove",
        "Steuerregel entfernt",
        Rows,
    ),
    entry(Action::SetTaxProfile, "tax.profile", "Steuerprofil", Rows),
    entry(Action::AddHandBooking, "hand.add", "Buchung von Hand", Rows),
    entry(
        Action::ChangeHandBooking,
        "hand.change",
        "Buchung von Hand geändert",
        Rows,
    ),
    entry(
        Action::RemoveHandBooking,
        "hand.remove",
        "Buchung von Hand entfernt",
        Rows,
    ),
    entry(
        Action::UndoHandChange,
        "hand.undo",
        "Änderung von Hand zurückgenommen",
        Rows,
    ),
    entry(
        Action::MoveToHandAccount,
        "hand.move",
        "Umbuchung auf ein Konto von Hand",
        Rows,
    ),
    entry(
        Action::CreateHandAccount,
        "account.create",
        "Konto von Hand angelegt",
        Rows,
    ),
    entry(
        Action::RemoveHandAccount,
        "account.remove",
        "Konto von Hand entfernt",
        Removal,
    ),
    entry(
        Action::RenameAccount,
        "account.name",
        "Name des Kontos",
        Rows,
    ),
    entry(
        Action::SetAccountKind,
        "account.kind",
        "Art des Kontos",
        Rows,
    ),
    entry(
        Action::SetOpeningBalance,
        "account.opening",
        "Anfangsstand",
        Rows,
    ),
    entry(
        Action::SetDepotValue,
        "depot.value",
        "Wert des Depots",
        Rows,
    ),
    entry(
        Action::ChangeDepotValue,
        "depot.value-change",
        "Wert des Depots geändert",
        Rows,
    ),
    entry(
        Action::RemoveDepotValue,
        "depot.value-remove",
        "Wert des Depots entfernt",
        Rows,
    ),
    entry(
        Action::DeclineDepotDeposit,
        "depot.decline",
        "Keine Einzahlung ins Depot",
        Rows,
    ),
    entry(
        Action::AskDepotDepositAgain,
        "depot.ask-again",
        "Einzahlung ins Depot wieder fragen",
        Rows,
    ),
    entry(
        Action::NotRecurring,
        "recurring.none",
        "Keine wiederkehrende Zahlung",
        Rows,
    ),
    entry(
        Action::DismissHint,
        "hint.dismiss",
        "Hinweis ausgeblendet",
        Rows,
    ),
    entry(
        Action::UndismissHint,
        "hint.undismiss",
        "Hinweis wieder gezeigt",
        Rows,
    ),
    entry(
        Action::AnswerQuestion,
        "review.answer",
        "Antwort in Prüfen",
        Rows,
    ),
    entry(
        Action::UndoFiling,
        "filing.undo",
        "Ablage zurückgenommen",
        Rows,
    ),
    entry(
        Action::DeleteDocument,
        "document.delete",
        "Dokument gelöscht",
        Outside,
    ),
    entry(
        Action::DeleteDocuments,
        "documents.delete",
        "Dokumente gelöscht",
        Outside,
    ),
    entry(
        Action::DeleteDuplicate,
        "document.delete-duplicate",
        "Doppeltes Dokument gelöscht",
        Outside,
    ),
    entry(
        Action::EmptyTrash,
        "trash.empty",
        "Papierkorb geleert",
        Outside,
    ),
    entry(
        Action::AddFolder,
        "folder.add",
        "Ordner beobachtet",
        Outside,
    ),
    entry(
        Action::RemoveFolder,
        "folder.remove",
        "Ordner nicht mehr beobachtet",
        Outside,
    ),
    entry(
        Action::MoveInbox,
        "folder.inbox",
        "Eingangsordner verschoben",
        Outside,
    ),
    entry(
        Action::SetDownloads,
        "folder.downloads",
        "Downloads",
        Outside,
    ),
    entry(
        Action::AddMailbox,
        "mailbox.add",
        "Postfach hinzugefügt",
        Outside,
    ),
    entry(
        Action::RemoveMailbox,
        "mailbox.remove",
        "Postfach entfernt",
        Outside,
    ),
    entry(
        Action::RecheckDownloads,
        "folder.downloads-recheck",
        "Downloads erneut geprüft",
        Outside,
    ),
    entry(
        Action::ReadDocument,
        "intake",
        "Dokument gelesen und geprüft",
        ByRule,
    ),
    entry(
        Action::NoteFiles,
        "folder.seen",
        "Dateien eines Ordners vorgemerkt",
        ByRule,
    ),
    entry(
        Action::CatchUp,
        "catch-up",
        "Beim Start nachgeführt",
        ByRule,
    ),
];

impl Action {
    /// The action stored under `code`, `None` for a code no action has.
    pub fn from_code(code: &str) -> Option<Action> {
        ACTIONS
            .iter()
            .find(|entry| entry.code == code)
            .map(|entry| entry.action)
    }

    /// The value stored in `changes.action`. It never changes once written, or the log loses its old entries.
    pub fn code(self) -> &'static str {
        self.entry().code
    }

    /// What "Warum?" names, in German.
    pub fn label(self) -> &'static str {
        self.entry().label
    }

    /// Whether `changes::undo` may take it back from its rows.
    pub fn undoable(self) -> bool {
        self.entry().reach == Reach::Rows
    }

    /// Whether `changes::preview` may run it and roll it back: the owner asks for it, and its whole effect lies in the
    /// archive.
    pub fn previewable(self) -> bool {
        matches!(self.entry().reach, Rows | Removal)
    }

    /// Whether it also changes files, folders or the credential store, which its rows do not show.
    pub fn reaches_outside(self) -> bool {
        self.entry().reach == Reach::Outside
    }

    fn entry(self) -> &'static Entry {
        &ACTIONS[self as usize]
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_action_finds_its_own_entry() {
        for (place, entry) in ACTIONS.iter().enumerate() {
            assert_eq!(entry.action as usize, place, "{}", entry.code);
            assert_eq!(Action::from_code(entry.code), Some(entry.action));
        }
        assert_eq!(ACTIONS.len(), Action::CatchUp as usize + 1);
    }

    #[test]
    fn no_two_actions_share_a_code_or_a_label() {
        let codes: BTreeSet<_> = ACTIONS.iter().map(|entry| entry.code).collect();
        let labels: BTreeSet<_> = ACTIONS.iter().map(|entry| entry.label).collect();
        assert_eq!(codes.len(), ACTIONS.len());
        assert_eq!(labels.len(), ACTIONS.len());
    }

    #[test]
    fn what_reaches_outside_the_archive_is_neither_undone_nor_previewed() {
        assert!(!Action::DeleteDocument.undoable());
        assert!(!Action::DeleteDocument.previewable());
        assert!(!Action::RemoveHandAccount.undoable());
        assert!(Action::RemoveHandAccount.previewable());
        assert!(Action::SetPartyCategory.undoable());
        assert!(Action::SetPartyCategory.previewable());
    }

    #[test]
    fn what_a_rule_does_in_the_background_is_neither_undone_nor_previewed() {
        for action in [Action::ReadDocument, Action::NoteFiles, Action::CatchUp] {
            assert!(!action.undoable(), "{}", action.code());
            assert!(!action.previewable(), "{}", action.code());
            assert!(!action.reaches_outside(), "{}", action.code());
        }
    }
}
