import type { RefObject } from "react";
import { useI18n } from "../i18n";
import type { ChosenCategory, CleanerRequest } from "../utils/cleanerSelection";
import { describeSize } from "../utils/cleanerSize";
import { itemsCount } from "../utils/itemsCount";
import { ConfirmDialog } from "./ConfirmDialog";

/** Até aqui os nomes cabem na linha; acima disso, ficam recolhidos. */
const FEW_NAMES = 4;

function ChosenRow({ choice }: { choice: ChosenCategory }) {
  const i18n = useI18n();
  const { lang, t, cleanerCategoryCopy } = i18n;
  const { cat, bytes, itemCount, names, bound } = choice;
  const items = itemsCount(itemCount, lang);
  const count = t(items.key, { count: items.count });
  // "0 B" não diz nada: ou não deu para medir, ou são itens vazios.
  const amount = bytes > 0 || bound.incomplete ? describeSize(bytes, bound, i18n) : count;
  return (
    <li>
      <strong>{cleanerCategoryCopy(cat.id).name}</strong>: {amount}
      {names.length > 0 && names.length <= FEW_NAMES && (
        <div className="modal-names">{names.join(", ")}</div>
      )}
      {names.length > FEW_NAMES && (
        <details className="modal-names">
          <summary>{t("cleanerShowDetails", { count: names.length })}</summary>
          {names.join(", ")}
        </details>
      )}
    </li>
  );
}

interface Props {
  request: CleanerRequest;
  returnFocus?: RefObject<HTMLElement | null>;
  onConfirm: () => void;
  onCancel: () => void;
}

/** Nada é apagado pela Limpeza sem passar por aqui. */
export function CleanerConfirmDialog({ request, returnFocus, onConfirm, onCancel }: Props) {
  const i18n = useI18n();
  const { t } = i18n;
  const has = (id: string) => request.ids.some((chosen) => chosen === id);
  const hasCaches = request.chosen.some(({ cat }) => cat.byParts);
  const notes = [
    has("trash") && t("cleanerConfirmTrash"),
    hasCaches && t("cleanerConfirmCaches"),
    has("user_tmp") && t("cleanerConfirmTmp"),
    request.chosen.some(({ cat }) => cat.requiresRoot) && t("cleanerConfirmRoot"),
  ].filter((note) => note !== false);

  return (
    <ConfirmDialog
      title={
        request.bytes > 0
          ? t("cleanerConfirmTitle", { size: describeSize(request.bytes, request.bound, i18n) })
          : t("cleanerConfirmTitleNoSize")
      }
      description={t("cleanerConfirmWarning")}
      action={t("cleanerConfirmAction")}
      returnFocus={returnFocus}
      onConfirm={onConfirm}
      onClose={onCancel}
    >
      {notes.map((note) => (
        <p key={note} className="dlg-desc">
          {note}
        </p>
      ))}
      <ul className="modal-list">
        {request.chosen.map((choice) => (
          <ChosenRow key={choice.cat.id} choice={choice} />
        ))}
      </ul>
      {request.leftOut > 0 && (
        <p className="dlg-desc">{t("cleanerConfirmLeftOut", { count: request.leftOut })}</p>
      )}
    </ConfirmDialog>
  );
}
