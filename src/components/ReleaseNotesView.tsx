import { useTranslation } from "react-i18next";
import ReactMarkdown from "react-markdown";

type Release = { version: string; notes?: string };
declare const __ATOLL_RELEASE__: Release;

export default function ReleaseNotesView({ available }: { available?: Release }) {
  const { t } = useTranslation("settings");

  function section(release: Release, installed: boolean) {
    return (
      <section className="settings-section">
        <h2 className="settings-section-label">
          {t(installed ? "pages.installedRelease" : "pages.availableRelease", { version: release.version })}
        </h2>
        <div className="release-notes-body">
          <ReactMarkdown skipHtml disallowedElements={["a", "img"]} unwrapDisallowed>
            {release.notes?.trim() || t("pages.noReleaseNotes")}
          </ReactMarkdown>
        </div>
      </section>
    );
  }

  return (
    <div className="settings-view" data-no-drag>
      <div className="settings-body">
        {available && section(available, false)}
        {section(__ATOLL_RELEASE__, true)}
      </div>
    </div>
  );
}
