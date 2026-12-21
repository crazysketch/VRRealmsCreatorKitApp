import { useTranslation } from "react-i18next";
import { BookOpen, ExternalLink, FileText, Globe, Globe2, MessagesSquare, Rocket, UserRound } from "lucide-react";
import DiscordIcon from "../components/DiscordIcon";
import { LINKS, openLink } from "../lib/api";

const DOCS = "https://vr-realms.com/docs/";
// The same guides, in the same groups, as the Learn tab of the kit's VR Realms window. Titles and lines are in the texts file.
const GUIDES: { id: string; items: [string, string][] }[] = [
  { id: "worlds", items: [["add", "add-things.html"], ["items", "props-items.html"], ["modes", "game-modes.html"], ["unity", "maps-unity.html"], ["cars", "maps-cars.html"], ["water", "maps-water.html"], ["audio", "maps-audio.html"], ["perf", "maps-performance.html"], ["test", "test-it.html"], ["publish", "publish.html"]] },
  { id: "avatars", items: [["import", "avatars-import.html"], ["vrm", "avatars-vrm.html"], ["mh", "avatars-metahuman.html"], ["parts", "avatars-parts.html"], ["looks", "avatars-looks.html"], ["physics", "avatars-physics.html"], ["face", "avatars-face.html"]] },
  { id: "more", items: [["api", "api.html"], ["nodes", "api-nodes.html"], ["lua", "api-lua.html"], ["window", "ugc-tools-panel.html"], ["update", "ugc-tools-update.html"], ["logs", "sending-logs.html"]] },
];

export default function Help() {
  const { t } = useTranslation();
  const faq = [1, 2, 3, 4, 5];
  const big = [
    { icon: Rocket, title: "help.startTitle", lead: "help.startLead", page: "start-here.html" },
    { icon: Globe2, title: "help.worldTitle", lead: "help.worldLead", page: "make-a-world.html" },
    { icon: UserRound, title: "help.avatarTitle", lead: "help.avatarLead", page: "make-an-avatar.html" },
  ];
  return (
    <div>
      <h1 className="page-title">{t("help.title")}</h1>

      <div className="card">
        <div className="card-header">
          <span className="card-title">{t("help.docsTitle")}</span>
          <button className="btn btn-secondary btn-sm" onClick={() => openLink("https://vr-realms.com/docs.php")}>
            <BookOpen size={13} /> {t("help.docsButton")}
          </button>
        </div>
        <div className="card-lead">{t("help.docsLead")}</div>
        <div className="guide-big">
          {big.map((b) => (
            <button className="make-tile" key={b.page} onClick={() => openLink(DOCS + b.page)}>
              <span className="make-head">
                <b.icon size={17} /> {t(b.title)}
              </span>
              <span className="make-lead">{t(b.lead)}</span>
            </button>
          ))}
        </div>
        <div className="guide-groups">
          {GUIDES.map((g) => (
            <div key={g.id}>
              <div className="guide-group-title">{t(`help.g.${g.id}.title`)}</div>
              {g.items.map(([id, page]) => (
                <button className="guide-link" key={id} onClick={() => openLink(DOCS + page)}>
                  <span className="guide-link-title">{t(`help.g.${g.id}.${id}.t`)}</span>
                  <span className="guide-link-sub">{t(`help.g.${g.id}.${id}.s`)}</span>
                </button>
              ))}
            </div>
          ))}
        </div>
      </div>

      <div className="help-grid">
        <div className="card">
          <div className="card-title mb-8">{t("help.discordTitle")}</div>
          <p className="text-sm text-dim mb-12" style={{ lineHeight: 1.5 }}>
            {t("help.discordLead")}
          </p>
          <div className="actions" style={{ marginTop: 0 }}>
            <button className="btn btn-discord btn-lg" onClick={() => openLink(LINKS.discord)}>
              <DiscordIcon size={18} /> {t("help.discordButton")}
            </button>
            <button className="btn btn-secondary btn-lg" onClick={() => openLink("https://vr-realms.com/forum/public/")}>
              <MessagesSquare size={15} /> {t("help.forumButton")}
            </button>
          </div>
        </div>

        <div className="card">
          <div className="card-title mb-12">{t("help.faqTitle")}</div>
          {faq.map((n) => (
            <div key={n}>
              <div className="faq-q">{t(`help.faq${n}q`)}</div>
              <div className="faq-a">{t(`help.faq${n}a`)}</div>
            </div>
          ))}
        </div>
      </div>

      <div className="card">
        <div className="card-title mb-8">{t("help.aboutTitle")}</div>
        <p className="text-sm text-dim" style={{ lineHeight: 1.6 }}>
          {t("help.aboutBody")}
          <br />
          {t("help.credits")}
          <br />
          <span className="text-muted">{t("help.thirdParty")}</span>
          <br />
          <span className="text-muted">{t("help.copyright")}</span>
        </p>
        <div className="actions">
          <button className="btn btn-secondary btn-sm" onClick={() => openLink(LINKS.website)}>
            <Globe size={13} /> {t("help.websiteButton")}
          </button>
          <button className="btn btn-secondary btn-sm" onClick={() => openLink(LINKS.steamStore)}>
            <ExternalLink size={13} /> {t("help.storeButton")}
          </button>
          <button className="btn btn-secondary btn-sm" onClick={() => openLink(LINKS.appLicense)}>
            <FileText size={13} /> {t("help.licenseButton")}
          </button>
          <button className="btn btn-secondary btn-sm" onClick={() => openLink(LINKS.appNotices)}>
            <FileText size={13} /> {t("help.noticesButton")}
          </button>
        </div>
      </div>
    </div>
  );
}
