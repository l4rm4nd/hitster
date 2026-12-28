import { useTranslation } from "react-i18next"
import ConfirmDeleteModal from "./confirm-delete"

export default function DeleteGameModal({
    onHide,
}: {
    onHide: (yes: boolean) => void
}) {
    const { t } = useTranslation()

    return (
        <ConfirmDeleteModal
            title={t("deleteGame")}
            question={t("deleteGameQuestion")}
            onHide={onHide}
        />
    )
}
