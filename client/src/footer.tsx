import { Trans, useTranslation } from "react-i18next"

export default function Footer() {
    const { t } = useTranslation()
    const year = new Date().getFullYear()

    return (
        <footer className="text-body-secondary small">
            <p>
                &copy; {year !== 2024 ? `2024 - ${year}` : "2024"} Toni Barth
                &amp; Friends. {t("allRightsReserved")}.{" "}
                <Trans
                    i18nKey="sourceCodeAvailableAt"
                    components={[
                        <a
                            href="https://github.com/l4rm4nd/hitster"
                            target="_blank"
                        />,
                    ]}
                />
            </p>
            <p>
                <Trans
                    i18nKey="ownedBy"
                    components={[
                        <a href="https://hitstergame.com/" target="_blank" />,
                    ]}
                />{" "}
                <Trans
                    i18nKey="issue"
                    components={[
                        <a
                            href="https://github.com/l4rm4nd/hitster/issues/new"
                            target="_blank"
                        />,
                    ]}
                />
            </p>
            <p>
                {t("version", {
                    version: "__VERSION__",
                })}{" "}
                (
                <a href="https://github.com/l4rm4nd/hitster/blob/__BRANCH__/CHANGELOG.md">
                    {t("changelog")}
                </a>
                )
            </p>
        </footer>
    )
}
