import type { ReactNode } from "react";
import { Button, Dialog } from "../ui";

type FormDialogProps = {
  open: boolean;
  onClose: () => void;
  title: string;
  size?: "narrow";
  /** The words of the primary button, which sends the form as Enter does. */
  submit: string;
  submitDisabled?: boolean;
  onSubmit: () => void;
  /** A button of its own before "Abbrechen". */
  extra?: ReactNode;
  formClassName?: string;
  children: ReactNode;
};

/** A dialog of one form with "Abbrechen" and the button that sends it. */
export function FormDialog({ open, onClose, title, size, submit, submitDisabled, onSubmit, extra, formClassName, children }: FormDialogProps) {
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size={size}
      title={title}
      actions={
        <>
          {extra}
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" disabled={submitDisabled} onClick={onSubmit}>
            {submit}
          </Button>
        </>
      }
    >
      <form
        className={formClassName}
        onSubmit={(event) => {
          event.preventDefault();
          onSubmit();
        }}
      >
        {children}
      </form>
    </Dialog>
  );
}
