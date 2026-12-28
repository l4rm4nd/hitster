import EventManager from "@lomray/event-manager"
import { useEffect } from "react"
import Button from "react-bootstrap/Button"
import Modal from "react-bootstrap/Modal"
import { useTranslation } from "react-i18next"
import { Events } from "../events"

export default function ConfirmDeleteModal({
    title,
    subject,
    question,
    onHide,
}: {
    title: string
    /** what is going to be deleted */
    subject?: string
    question: string
    onHide: (yes: boolean) => void
}) {
    const { t } = useTranslation()

    useEffect(() => {
        EventManager.publish(Events.popup)
    }, [])

    return (
        <Modal show onHide={() => onHide(false)}>
            <Modal.Header closeButton closeLabel={t("cancel")}>
                <Modal.Title>{title}</Modal.Title>
            </Modal.Header>
            <Modal.Body>
                {subject ? <p className="fw-bold">{subject}</p> : null}
                {question}
            </Modal.Body>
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
