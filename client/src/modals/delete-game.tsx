import EventManager from "@lomray/event-manager"
import { useEffect } from "react"
import Button from "react-bootstrap/Button"
import Modal from "react-bootstrap/Modal"
import { useTranslation } from "react-i18next"
import { Events } from "../events"

export default function DeleteGameModal({
    onHide,
}: {
    onHide: (yes: boolean) => void
}) {
    const { t } = useTranslation()

    useEffect(() => {
        EventManager.publish(Events.popup)
    }, [])

    return (
        <Modal show onHide={() => onHide(false)}>
            <Modal.Header closeButton closeLabel={t("cancel")}>
                <Modal.Title>{t("deleteGame")}</Modal.Title>
            </Modal.Header>
            <Modal.Body>{t("deleteGameQuestion")}</Modal.Body>
            <Modal.Footer>
                <Button
                    variant="outline-secondary"
                    onClick={() => onHide(false)}
                >
                    {t("cancel")}
                </Button>
                <Button variant="danger" onClick={() => onHide(true)}>
                    {t("delete")}
                </Button>
            </Modal.Footer>
        </Modal>
    )
}
