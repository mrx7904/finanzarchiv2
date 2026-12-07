import { type FormEvent, useEffect, useState } from "react";
import { type TaxProfileRow, type TaxYearRow_Serialize as TaxYearRow, commands } from "../bindings";
import { Button, Failure, Switch, TextField } from "../ui";
import { type ProfileTexts, commuteLine, homeofficeLine, profileTexts, ratesLine, readProfile } from "./steuern";

/** The tax profile, what no document shows, with the two lump sums written out from it. */
export function ProfileForm({ row, year, onSaved }: { row: TaxYearRow; year: number; onSaved: () => void }) {
  const [profile, setProfile] = useState<TaxProfileRow>(row.profile);
  // The numbers stay as typed until they are saved: read on every key, "12,50" would lose its comma.
  const [texts, setTexts] = useState<ProfileTexts>(() => profileTexts(row.profile));
  const [saved, setSaved] = useState(false);
  const [profileFailure, setProfileFailure] = useState<string | null>(null);
  useEffect(() => {
    setProfile(row.profile);
    setTexts(profileTexts(row.profile));
  }, [row.profile]);
  const typed = (field: keyof ProfileTexts) => ({
    value: texts[field],
    onChange: (value: string) => {
      setTexts({ ...texts, [field]: value });
      setSaved(false);
    },
  });
  const save = (event: FormEvent) => {
    event.preventDefault();
    const readOrWhy = readProfile(texts, profile);
    if ("error" in readOrWhy) {
      setProfileFailure(readOrWhy.error);
      return;
    }
    void commands.setTaxProfile(year, readOrWhy.profile).then((result) => {
      if (result.status === "ok") {
        setSaved(true);
        setProfileFailure(null);
        onSaved();
      } else setProfileFailure(result.error.message);
    });
  };
  return (
    <form className="flex flex-col gap-3" onSubmit={save}>
      <div className="grid grid-cols-2 gap-3">
        <TextField label="Kilometer zur Arbeit" inputMode="numeric" {...typed("commuteKm")} />
        <TextField label="Tage im Büro" inputMode="numeric" {...typed("commuteDays")} />
        <TextField label="Tage zu Hause" inputMode="numeric" {...typed("homeofficeDays")} />
        <TextField label="Zuschuss Arbeitsweg" inputMode="decimal" suffix="€" {...typed("employerCommuteCents")} />
      </div>
      <Switch label="Eigenes Auto" checked={profile.ownCar} onChange={(ownCar) => setProfile({ ...profile, ownCar })} />
      {lumpSums(row, year)}
      <div className="flex items-center gap-3">
        <Button type="submit" kind="primary" size="small">
          Sichern
        </Button>
        {saved && <span className="text-small text-fg-muted">Gesichert</span>}
      </div>
      <Failure text={profileFailure} />
    </form>
  );
}

function lumpSums(row: TaxYearRow, year: number) {
  return (
    <>
      {row.commute ? (
        <div className="flex flex-col gap-0.5 text-small">
          <span className="flex justify-between gap-3 font-medium">
            <span>Entfernungspauschale</span>
            <span className="tabular-nums">{row.commute.result.text}</span>
          </span>
          <span className="text-fg-muted">{commuteLine(row.commute)}</span>
          <span className="text-fg-muted">{ratesLine(row.commute, year)}</span>
        </div>
      ) : (
        <p className="text-small text-fg-muted">Für {year} sind keine Werte hinterlegt, deshalb rechnet das Archiv keine Pauschale.</p>
      )}
      {row.homeofficeParts && (
        <div className="flex flex-col gap-0.5 text-small">
          <span className="flex justify-between gap-3 font-medium">
            <span>Homeoffice-Pauschale</span>
            <span className="tabular-nums">{row.homeofficeParts.result.text}</span>
          </span>
          <span className="text-fg-muted">
            {homeofficeLine(row.homeofficeParts)}, höchstens {row.homeofficeParts.max.text} im Jahr
          </span>
        </div>
      )}
    </>
  );
}
