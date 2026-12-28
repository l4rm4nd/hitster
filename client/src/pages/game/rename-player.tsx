import { useMemo, useState } from "react"
import Alert from "react-bootstrap/Alert"
import Button from "react-bootstrap/Button"
import Form from "react-bootstrap/Form"
import Modal from "react-bootstrap/Modal"
import { useTranslation } from "react-i18next"
import GameService from "../../services/games.service"
import { getErrorMessage, MAX_NAME_LENGTH, saveName } from "../../utils"

export default function RenamePlayer({
    gameId,
    currentName,
    onHide,
}: {
    gameId: string
    currentName: string
    onHide: (newName?: string) => void
}) {
    const gameService = useMemo(() => new GameService(), [])
    const { t } = useTranslation()
    const [name, setName] = useState(currentName)
    const [error, setError] = useState<string | null>(null)

    return (
        <Modal show onHide={() => onHide()}>
            <Modal.Header closeButton closeLabel={t("cancel")}>
                <Modal.Title>{t("changeName")}</Modal.Title>
            </Modal.Header>
            <Modal.Body>
                <Form
                    onSubmit={async (e) => {
                        e.preventDefault()
                        // do not remember random names
                        if (name.trim() === currentName) return onHide()
                        try {
                            await gameService.rename(gameId, name)
                            saveName(name)
                            onHide(name.trim())
                        } catch (e) {
                            setError(getErrorMessage(e))
                        }
                    }}
                >
                    <Form.Group className="mb-3" controlId="rename-player">
                        <Form.Label>{t("yourName")}</Form.Label>
                        <Form.Control
                            type="text"
                            autoFocus
                            autoComplete="nickname"
                            maxLength={MAX_NAME_LENGTH}
                            value={name}
                            onFocus={(e) => e.currentTarget.select()}
                            onChange={(e) => setName(e.currentTarget.value)}
                        />
                    </Form.Group>
                    {error !== null ? (
                        <Alert variant="danger">{error}</Alert>
                    ) : null}
                    <Button type="submit" disabled={name.trim() === ""}>
                        {t("save")}
                    </Button>
                </Form>
            </Modal.Body>
        </Modal>
    )
}
