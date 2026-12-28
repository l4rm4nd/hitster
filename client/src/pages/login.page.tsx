import { Helmet } from "@dr.pogodin/react-helmet"
import { useState } from "react"
import Alert from "react-bootstrap/Alert"
import Button from "react-bootstrap/Button"
import BsForm from "react-bootstrap/Form"
import { useTranslation } from "react-i18next"
import { Form, Link, useActionData, useNavigation } from "react-router"
import FA from "../focus-anchor"
import { getResponseMessage } from "../utils"
import PasswordInput from "./password-input"

export default function Login() {
    const response = useActionData() as
        | { success: boolean; message: string }
        | undefined
    const submitting = useNavigation().state !== "idle"
    const [username, setUsername] = useState("")
    const [password, setPassword] = useState("")
    const { t } = useTranslation()

    return (
        <>
            <Helmet>
                <title>{t("login")} - Hitster</title>
            </Helmet>
            <div className="panel auth-form">
                <FA>
                    <h2>{t("login")}</h2>
                </FA>
                <p>{t("accountHint")}</p>
                {response?.success === false && !submitting ? (
                    <Alert variant="danger">
                        {getResponseMessage(response.message)}
                    </Alert>
                ) : null}
                <Form method="post">
                    <BsForm.Group className="mb-3" controlId="login-username">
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
                            onChange={(e) => setUsername(e.currentTarget.value)}
                        />
                    </BsForm.Group>
                    <PasswordInput
                        id="login-password"
                        name="password"
                        label={t("password")}
                        autoComplete="current-password"
                        value={password}
                        onChange={setPassword}
                    />
                    <Button
                        type="submit"
                        size="lg"
                        className="w-100"
                        disabled={submitting}
                    >
                        {t("login")}
                    </Button>
                </Form>
                <p className="auth-switch">
                    {t("noAccountYet")}{" "}
                    <Link to="/register">{t("register")}</Link>
                </p>
            </div>
        </>
    )
}
