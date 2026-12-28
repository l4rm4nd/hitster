import { useState } from "react"
import Button from "react-bootstrap/Button"
import Form from "react-bootstrap/Form"
import InputGroup from "react-bootstrap/InputGroup"
import { useTranslation } from "react-i18next"
import { BsEye, BsEyeSlash } from "react-icons/bs"

/** a password field whose content can be shown, as typing passwords on phones is error-prone */
export default function PasswordInput({
    id,
    name,
    label,
    value,
    onChange,
    autoComplete,
    error,
}: {
    id: string
    name?: string
    label: string
    value: string
    onChange: (value: string) => void
    autoComplete: "current-password" | "new-password"
    error?: string
}) {
    const { t } = useTranslation()
    const [visible, setVisible] = useState(false)

    return (
        <Form.Group className="mb-3" controlId={id}>
            <Form.Label>{label}</Form.Label>
            <InputGroup hasValidation>
                <Form.Control
                    type={visible ? "text" : "password"}
                    name={name}
                    required
                    autoComplete={autoComplete}
                    autoCapitalize="none"
                    autoCorrect="off"
                    spellCheck={false}
                    value={value}
                    isInvalid={error !== undefined}
                    aria-describedby={error ? `${id}-error` : undefined}
                    onChange={(e) => onChange(e.currentTarget.value)}
                />
                <Button
                    variant="outline-secondary"
                    aria-label={t("showPassword")}
                    aria-pressed={visible}
                    title={t("showPassword")}
                    onClick={() => setVisible((v) => !v)}
                >
                    {visible ? (
                        <BsEyeSlash aria-hidden={true} />
                    ) : (
                        <BsEye aria-hidden={true} />
                    )}
                </Button>
                <Form.Control.Feedback type="invalid" id={`${id}-error`}>
                    {error}
                </Form.Control.Feedback>
            </InputGroup>
        </Form.Group>
    )
}
