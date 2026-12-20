// The edit card of My creations: change what a published item says on Steam, who can see it, or delete it,
// with no Unreal and no new upload. Only the fields that were changed are sent.

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Eye, EyeOff, ImagePlus, Trash2, Users, X } from "lucide-react";
import { call, openLink, pickPicture, type Creation, type ItemDetails, type WorkshopReply } from "../lib/api";

const TITLE_MAX = 128;
const DESCRIPTION_MAX = 8000;

/** Steam's numbers for who can see an item. */
export const VISIBILITY = { public: 0, friends: 1, hidden: 2 } as const;

export interface Saved {
  title?: string;
  visibility?: number;
  deleted?: boolean;
  /** The picture was replaced: Steam serves the new one after a moment, so the tile reloads. */
  picture?: boolean;
}

export default function EditCreation({ item, visibilityNow, onClose, onSaved }: { item: Creation; visibilityNow: number | null; onClose: () => void; onSaved: (s: Saved) => void }) {
  const { t } = useTranslation();
  const world = item.kind === "world";
  const [details, setDetails] = useState<ItemDetails | null>(null);
  const [title, setTitle] = useState(item.title);
  const [description, setDescription] = useState("");
  const [visibility, setVisibility] = useState<number>(visibilityNow ?? VISIBILITY.public);
  const [picture, setPicture] = useState<string | null>(null);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState<"" | "save" | "delete">("");
  const [error, setError] = useState("");
  const [done, setDone] = useState("");
  const [askDelete, setAskDelete] = useState(false);

  useEffect(() => {
    let alive = true;
    call<ItemDetails>("get_item_details", { id: item.id })
      .then((d) => {
        if (!alive) return;
        setDetails(d);
        if (d.found) {
          setTitle(d.title || item.title);
          setDescription(d.description);
          if (d.visibility != null && visibilityNow == null) setVisibility(d.visibility === 3 ? VISIBILITY.hidden : d.visibility);
        }
      })
      .catch(() => alive && setDetails({ id: item.id, title: "", description: "", visibility: null, found: false }));
    return () => {
      alive = false;
    };
  }, [item.id, item.title, visibilityNow]);

  const startTitle = details?.found ? details.title || item.title : item.title;
  const startDescription = details?.found ? details.description : "";
  const startVisibility = visibilityNow ?? (details?.found && details.visibility != null ? (details.visibility === 3 ? VISIBILITY.hidden : details.visibility) : VISIBILITY.public);
  const titleChanged = title.trim() !== startTitle.trim();
  // With no record from Steam to compare against, a description is only sent once something was typed.
  const descriptionChanged = details?.found ? description !== startDescription : description.trim() !== "";
  const visibilityChanged = visibility !== startVisibility;
  const changed = titleChanged || descriptionChanged || visibilityChanged || !!picture;
  const titleBad = title.trim() === "" || title.trim().length > TITLE_MAX;

  const save = async () => {
    setError("");
    setDone("");
    setBusy("save");
    try {
      const reply = await call<WorkshopReply>("update_item", {
        id: item.id,
        title: titleChanged ? title.trim() : null,
        description: descriptionChanged ? description : null,
        preview: picture,
        visibility: visibilityChanged ? visibility : null,
        changeNote: note.trim() || null,
      });
      if (!reply.ok) {
        setError(reply.message || t("edit.failed"));
        return;
      }
      setDone(reply.needsAgreement ? t("edit.savedAgreement") : visibilityChanged && visibility === VISIBILITY.hidden ? t("edit.savedHidden") : t("edit.saved"));
      onSaved({ title: titleChanged ? title.trim() : undefined, visibility: visibilityChanged ? visibility : undefined, picture: !!picture });
      setPicture(null);
      setNote("");
      setDetails((d) => (d ? { ...d, found: true, title: title.trim(), description, visibility } : d));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy("");
    }
  };

  const remove = async () => {
    setError("");
    setBusy("delete");
    try {
      const reply = await call<WorkshopReply>("delete_item", { id: item.id, confirm: item.id });
      if (!reply.ok) {
        setError(reply.message || t("edit.failed"));
        setAskDelete(false);
        return;
      }
      onSaved({ deleted: true });
      onClose();
    } catch (e) {
      setError(String(e));
      setAskDelete(false);
    } finally {
      setBusy("");
    }
  };

  const choose = async () => {
    const picked = await pickPicture(t("edit.pictureDialog"));
    if (picked) setPicture(picked);
  };

  const options: { value: number; icon: JSX.Element; label: string; hint: string }[] = [
    { value: VISIBILITY.public, icon: <Eye size={14} />, label: t("edit.public"), hint: t(world ? "edit.publicHintWorld" : "edit.publicHintAvatar") },
    { value: VISIBILITY.friends, icon: <Users size={14} />, label: t("edit.friends"), hint: t("edit.friendsHint") },
    { value: VISIBILITY.hidden, icon: <EyeOff size={14} />, label: t("edit.hidden"), hint: t("edit.hiddenHint") },
  ];

  return (
    <div className="modal-back" onMouseDown={(e) => e.target === e.currentTarget && !busy && onClose()}>
      <div className="modal" role="dialog" aria-modal="true" aria-label={t("edit.title", { name: item.title })}>
        <div className="modal-head">
          <div>
            <div className="modal-title">{t(world ? "edit.headWorld" : "edit.headAvatar")}</div>
            <div className="text-muted text-sm">{t("edit.lead")}</div>
          </div>
          <button className="icon-btn" onClick={onClose} disabled={!!busy} aria-label={t("common.close")}>
            <X size={16} />
          </button>
        </div>

        <div className="edit-grid">
          <div>
            <div className="edit-pic">
              {item.preview ? <img src={item.preview} alt="" className={picture ? "old" : ""} /> : <div className="creation-pic-none" />}
              {picture && <span className="edit-pic-new">{picture.split(/[\\/]/).pop()}</span>}
            </div>
            <button className="btn btn-secondary btn-sm" style={{ marginTop: 8, width: "100%" }} onClick={choose} disabled={!!busy}>
              <ImagePlus size={13} /> {picture ? t("edit.pictureOther") : t("edit.pictureChoose")}
            </button>
            <div className="hint">{picture ? t("edit.pictureNew") : t("edit.pictureHint")}</div>
          </div>

          <div>
            <div className="field-label">
              {t("edit.fieldTitle")} <span className="count">{title.trim().length} / {TITLE_MAX}</span>
            </div>
            <input value={title} onChange={(e) => setTitle(e.target.value)} maxLength={TITLE_MAX + 20} disabled={!!busy} style={{ width: "100%" }} />

            <div className="field-label" style={{ marginTop: 12 }}>
              {t("edit.fieldDescription")} <span className="count">{description.length} / {DESCRIPTION_MAX}</span>
            </div>
            <textarea
              value={description}
              onChange={(e) => setDescription(e.target.value.slice(0, DESCRIPTION_MAX))}
              rows={5}
              disabled={!!busy}
              placeholder={details && !details.found ? t("edit.descriptionUnknown") : t(world ? "edit.descriptionWorld" : "edit.descriptionAvatar")}
              style={{ width: "100%", resize: "vertical" }}
            />

            <div className="field-label" style={{ marginTop: 12 }}>
              {t("edit.fieldWho")}
            </div>
            <div className="who-list">
              {options.map((o) => (
                <button key={o.value} className={`who ${visibility === o.value ? "on" : ""}`} onClick={() => setVisibility(o.value)} disabled={!!busy}>
                  <span className="who-name">
                    {o.icon} {o.label}
                  </span>
                  <span className="who-hint">{o.hint}</span>
                </button>
              ))}
            </div>

            <div className="field-label" style={{ marginTop: 12 }}>
              {t("edit.fieldNote")}
            </div>
            <input value={note} onChange={(e) => setNote(e.target.value)} maxLength={300} disabled={!!busy} placeholder={t("edit.notePlaceholder")} style={{ width: "100%" }} />
          </div>
        </div>

        {error && <div className="message error">{error}</div>}
        {done && <div className="message ok">{done}</div>}

        <div className="modal-foot">
          {!askDelete ? (
            <button className="btn btn-ghost-danger btn-sm" onClick={() => setAskDelete(true)} disabled={!!busy}>
              <Trash2 size={13} /> {t("edit.delete")}
            </button>
          ) : (
            <div className="delete-ask">
              <span>{t("edit.deleteAsk", { name: item.title || item.id })}</span>
              <button className="btn btn-danger btn-sm" onClick={remove} disabled={!!busy}>
                {busy === "delete" ? t("edit.deleting") : t("edit.deleteYes")}
              </button>
              <button className="btn btn-secondary btn-sm" onClick={() => setAskDelete(false)} disabled={!!busy}>
                {t("edit.deleteNo")}
              </button>
            </div>
          )}
          <div className="actions" style={{ marginLeft: "auto" }}>
            <button className="btn btn-secondary" onClick={() => item.url && openLink(item.url)} disabled={!item.url}>
              {t("creations.open")}
            </button>
            <button className="btn btn-accent" onClick={save} disabled={!!busy || !changed || titleBad}>
              {busy === "save" ? t("edit.saving") : t("edit.save")}
            </button>
          </div>
        </div>
        <div className="hint">{t("edit.footnote")}</div>
      </div>
    </div>
  );
}
