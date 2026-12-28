import { Helmet } from "@dr.pogodin/react-helmet"
import { useEffect, useState } from "react"
import Alert from "react-bootstrap/Alert"
import Button from "react-bootstrap/Button"
import BsForm from "react-bootstrap/Form"
import { useTranslation } from "react-i18next"
import { Form, Link, useActionData, useNavigation } from "react-router"
import FA from "../focus-anchor"
import { getResponseMessage, getSavedName } from "../utils"
import PasswordInput from "./password-input"

export default function Registration() {
    const response = useActionData() as
        | { success: boolean; message: string }
        | undefined
    const submitting = useNavigation().state !== "idle"
    const [username, setUsername] = useState(getSavedName)
    const [password, setPassword] = useState("")
    const [passwordRepetition, setPasswordRepetition] = useState("")
    const { t } = useTranslation()
    const [altchaVerified, setAltchaVerified] = useState(false)
    const [available, setAvailable] = useState(true)
    const mismatch =
        passwordRepetition !== "" && password !== passwordRepetition

    // without a key for the captcha, the server doesn't accept any registrations
    useEffect(() => {
        void fetch("/api/altcha").then((res) =>
            setAvailable(res.status !== 204),
        )
    }, [])

    useEffect(() => {
        import("altcha")

        // Listen for Altcha verification
        const interval = setInterval(() => {
            const widget = document.querySelector("altcha-widget")
            if (widget) {
                widget.addEventListener("statechange", (e) => {
                    // @ts-expect-error event type not typed
                    setAltchaVerified(e.detail.state === "verified")
                })
                clearInterval(interval)
            }
        }, 100)

        return () => clearInterval(interval)
    }, [setAltchaVerified])

    return (
        <>
            <Helmet>
                <title>{t("register")} - Hitster</title>
            </Helmet>
            <div className="panel auth-form">
                <FA>
                    <h2>{t("register")}</h2>
                </FA>
                {response?.success === true ? (
                    <>
                        <Alert variant="success">
                            {t("registrationSuccessful")}
                        </Alert>
                        <Link to="/" className="btn btn-primary btn-lg w-100">
                            {t("gameLobby")}
                        </Link>
                    </>
                ) : !available ? (
                    <Alert variant="info">{t("registrationDisabled")}</Alert>
                ) : (
                    <>
                        <p>{t("accountHint")}</p>
                        {response?.success === false && !submitting ? (
                            <Alert variant="danger">
                                {getResponseMessage(response.message)}
                            </Alert>
                        ) : null}
                        <Form method="post">
                            <BsForm.Group
                                className="mb-3"
                                controlId="register-username"
                            >
                                <BsForm.Label>{t("username")}</BsForm.Label>
                                <BsForm.Control
                                    type="text"
                                    name="username"
                                    required
                                    autoComplete="username"
                                    autoCapitalize="none"
                                    autoCorrect="off"
                                    spellCheck={false}
                                    enterKeyHint="next"
                                    value={username}
                                    onChange={(e) =>
                                        setUsername(e.currentTarget.value)
                                    }
                                />
                            </BsForm.Group>
                            <PasswordInput
                                id="register-password"
                                name="password"
                                label={t("password")}
                                autoComplete="new-password"
                                value={password}
                                onChange={setPassword}
                            />
                            <PasswordInput
                                id="register-password-repetition"
                                label={t("repeatPassword")}
                                autoComplete="new-password"
                                value={passwordRepetition}
                                onChange={setPasswordRepetition}
                                error={
                                    mismatch ? t("passwordMismatch") : undefined
                                }
                            />
                            <altcha-widget
                                challengeurl="/api/altcha"
                                name="altchaToken"
                                auto="onfocus"
                            />
                            <Button
                                type="submit"
                                size="lg"
                                className="w-100 mt-3"
                                disabled={
                                    submitting ||
                                    !altchaVerified ||
                                    username.trim() === "" ||
                                    password === "" ||
                                    password !== passwordRepetition
                                }
                            >
                                {t("register")}
                            </Button>
                        </Form>
                        <p className="auth-switch">
                            {t("alreadyRegistered")}{" "}
                            <Link to="/login">{t("login")}</Link>
                        </p>
                    </>
                )}
            </div>
        </>
    )
}
