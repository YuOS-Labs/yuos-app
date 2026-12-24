#include <QApplication>
#include <QBuffer>
#include <QCloseEvent>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QHash>
#include <QIcon>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QMainWindow>
#include <QMimeDatabase>
#include <QProcess>
#include <QSettings>
#include <QTimer>
#include <QUrl>
#include <QUrlQuery>
#include <QWebChannel>
#include <QWebEnginePage>
#include <QWebEngineProfile>
#include <QWebEngineSettings>
#include <QWebEngineUrlRequestJob>
#include <QWebEngineUrlScheme>
#include <QWebEngineUrlSchemeHandler>
#include <QWebEngineView>
#include <QWindow>

#include <cstdlib>
#include <unistd.h>

namespace {

constexpr auto kScheme = "yuos-notes";
constexpr auto kPython = "/usr/bin/python3";

QByteArray contents(const QString &path) {
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
}

// The language of the window and its text, from the page's own table.
struct {
    QString tag = "en";
    QJsonObject strings;
} language;

// Picks the first of the user's languages that Notes has.
void loadLanguage(const QString &web) {
    for (const QString &tag : QLocale::system().uiLanguages()) {
        if (tag.startsWith("en")) return;
        const QByteArray table = contents(web + "/locales/" + tag + ".json");
        if (table.isEmpty()) continue;
        language.tag = tag;
        language.strings = QJsonDocument::fromJson(table).object();
        return;
    }
}

QString localized(const char *english) {
    const QString text = QString::fromUtf8(english);
    return language.strings.value(text).toString(text);
}

// The installed package, or the source tree when it is run from there.
struct Paths {
    QString app;
    QString web;
    QString shared;
    QString sdk;

    static Paths find() {
        const QString source = qEnvironmentVariable("YUOS_NOTES_SOURCE");
        if (!source.isEmpty()) {
            const QDir root(source);
            return {root.filePath("products/notes/apps/yuos-notes"), root.filePath("products/notes/web"),
                    root.filePath("shared/web"), root.filePath("yuos-sdk/python/src")};
        }
        const QDir package(QFileInfo("/proc/self/exe").canonicalPath() + "/..");
        return {package.canonicalPath(), package.filePath("web"), package.filePath("web/shared"),
                "/usr/lib/yuos/python"};
    }
};

void preparePython(const Paths &paths) {
    qputenv("PYTHONPATH", QFile::encodeName(paths.app + ":" + paths.sdk));
    qputenv("PYTHONDONTWRITEBYTECODE", "1");
    qputenv("PYTHONNOUSERSITE", "1");
}

class Files final : public QWebEngineUrlSchemeHandler {
public:
    Files(const Paths &paths, QObject *parent)
        : QWebEngineUrlSchemeHandler(parent), m_web(paths.web), m_shared(paths.shared) {}

    void requestStarted(QWebEngineUrlRequestJob *job) override {
        const QString path = QDir::cleanPath(job->requestUrl().path()).mid(1);
        QByteArray body;
        if (path == "shared/client.js") {
            body = contents(":/qtwebchannel/qwebchannel.js") + contents(":/client.js")
                + "YuOsLocale.localize(\"" + language.tag.toUtf8() + "\", "
                + QJsonDocument(language.strings).toJson(QJsonDocument::Compact) + ");\n";
        } else if (path.startsWith("shared/")) {
            body = contents(m_shared + path.mid(6));
        } else if (!path.startsWith("..")) {
            body = contents(m_web + "/" + path);
        }
        if (body.isEmpty()) {
            job->fail(QWebEngineUrlRequestJob::UrlNotFound);
            return;
        }
        auto *buffer = new QBuffer(job);
        buffer->setData(body);
        job->reply(QMimeDatabase().mimeTypeForFile(path, QMimeDatabase::MatchExtension).name().toUtf8(), buffer);
    }

private:
    QString m_web;
    QString m_shared;
};

} // namespace

class Bridge;

class Window final : public QMainWindow {
public:
    Window(QWebEngineProfile *profile, Bridge *bridge, const QString &id, const QString &note, const QString &first);

protected:
    void closeEvent(QCloseEvent *event) override {
        if (m_saved) {
            QMainWindow::closeEvent(event);
            return;
        }
        // Typing is saved after a short pause; closing doesn't wait for it.
        event->ignore();
        hide();
        m_view->page()->runJavaScript("dispatchEvent(new Event('pagehide'))");
        QTimer::singleShot(250, this, [this] {
            m_saved = true;
            close();
        });
    }

private:
    QWebEngineView *m_view;
    bool m_saved = false;
};

class Bridge final : public QObject {
    Q_OBJECT

public:
    Bridge(const Paths &paths, QWebEngineProfile *profile) : m_profile(profile) {
        m_worker.setWorkingDirectory(paths.app);
        m_worker.setProcessChannelMode(QProcess::ForwardedErrorChannel);
        connect(&m_worker, &QProcess::readyReadStandardOutput, this, [this] {
            while (m_worker.canReadLine()) {
                const QJsonObject reply = QJsonDocument::fromJson(m_worker.readLine()).object();
                const bool ok = reply["ok"].toBool();
                emit settled(reply["id"].toString(), ok,
                             ok ? QString::fromUtf8(QJsonDocument(reply["result"].toObject()).toJson(QJsonDocument::Compact))
                                : reply["error"].toString());
            }
        });
        m_worker.start(kPython, {"-B", "-u", paths.app + "/main.py"});
    }

    ~Bridge() override {
        m_worker.closeWriteChannel();
        m_worker.waitForFinished(3000);
    }

    void show(const QString &note, const QString &first = {}) {
        const QString id = QString::number(++m_count);
        auto *window = new Window(m_profile, this, id, note, first);
        window->setAttribute(Qt::WA_DeleteOnClose);
        m_windows.insert(id, window);
        connect(window, &QObject::destroyed, this, [this, id] {
            m_windows.remove(id);
            if (m_windows.isEmpty()) QApplication::quit();
        });
        window->show();
    }

    Q_INVOKABLE void invoke(const QString &id, const QString &name, const QString &args) {
        if (m_worker.state() == QProcess::NotRunning) {
            emit settled(id, false, localized("Notes has stopped. Open it again."));
            return;
        }
        const QJsonObject request{{"id", id}, {"name", name}, {"args", QJsonDocument::fromJson(args.toUtf8()).object()}};
        m_worker.write(QJsonDocument(request).toJson(QJsonDocument::Compact) + '\n');
    }

    Q_INVOKABLE void keepLayout(const QString &layout) { m_settings.setValue("layout", layout); }
    QString layout() const { return m_settings.value("layout").toString(); }

    Q_INVOKABLE void openNote(const QString &note) { show(note); }

    Q_INVOKABLE void openLink(const QString &href) {
        const QUrl url(href);
        if (QStringList{"http", "https", "mailto", "tel"}.contains(url.scheme())) QDesktopServices::openUrl(url);
    }

    Q_INVOKABLE void act(const QString &id, const QString &action) {
        QMainWindow *window = m_windows.value(id);
        if (!window) return;
        if (action == "move") window->windowHandle()->startSystemMove();
        else if (action == "minimize") window->showMinimized();
        else if (action == "maximize") window->isMaximized() ? window->showNormal() : window->showMaximized();
        else if (action == "close") window->close();
    }

signals:
    void settled(const QString &id, bool ok, const QString &payload);

private:
    QWebEngineProfile *m_profile;
    QProcess m_worker;
    QSettings m_settings{qEnvironmentVariable("YUOS_DATA_DIR") + "/window.ini", QSettings::IniFormat};
    QHash<QString, QMainWindow *> m_windows;
    int m_count = 0;
};

Window::Window(QWebEngineProfile *profile, Bridge *bridge, const QString &id, const QString &note, const QString &first)
    : m_view(new QWebEngineView(this)) {
    setWindowFlag(Qt::FramelessWindowHint);
    resize(note.isEmpty() ? QSize(1180, 760) : QSize(520, 600));
    setMinimumSize(note.isEmpty() ? QSize(640, 440) : QSize(320, 280));

    auto *page = new QWebEnginePage(profile, m_view);
    page->setBackgroundColor(palette().color(QPalette::Base));
    page->settings()->setAttribute(QWebEngineSettings::JavascriptCanAccessClipboard, true);
    page->settings()->setAttribute(QWebEngineSettings::JavascriptCanPaste, true);
    auto *channel = new QWebChannel(page);
    channel->registerObject("notes", bridge);
    page->setWebChannel(channel);
    connect(page, &QWebEnginePage::titleChanged, this, &QWidget::setWindowTitle);
    m_view->setPage(page);
    m_view->setContextMenuPolicy(Qt::NoContextMenu);
    setCentralWidget(m_view);

    QUrlQuery query{{"window", id}};
    if (!note.isEmpty()) query.addQueryItem("note", note);
    if (!first.isEmpty()) query.addQueryItem("first", first);
    if (!bridge->layout().isEmpty()) query.addQueryItem("layout", bridge->layout());
    QUrl url(QString("%1://app/index.html").arg(kScheme));
    url.setQuery(query);
    m_view->load(url);
}

int main(int argc, char *argv[]) {
    const Paths paths = Paths::find();
    preparePython(paths);
    if (qEnvironmentVariable("YUOS_MCP_SERVER") == "1") {
        const QByteArray script = QFile::encodeName(paths.app + "/server.py");
        if (::chdir(QFile::encodeName(paths.app).constData()) == 0) {
            ::execl(kPython, kPython, "-B", script.constData(), nullptr);
        }
        return 127;
    }

    // Yu OS already confines the App, and its sandbox doesn't allow another inside.
    qputenv("QTWEBENGINE_DISABLE_SANDBOX", "1");

    QWebEngineUrlScheme scheme(kScheme);
    scheme.setSyntax(QWebEngineUrlScheme::Syntax::Host);
    scheme.setFlags(QWebEngineUrlScheme::SecureScheme | QWebEngineUrlScheme::LocalScheme
                    | QWebEngineUrlScheme::LocalAccessAllowed);
    QWebEngineUrlScheme::registerScheme(scheme);

    QApplication app(argc, argv);
    loadLanguage(paths.web);
    QApplication::setApplicationName("Notes");
    QApplication::setDesktopFileName("com.yuos.Notes");
    // A closing window hides first, so the last one is counted by the bridge.
    QApplication::setQuitOnLastWindowClosed(false);
    QApplication::setWindowIcon(QIcon::fromTheme("com.yuos.Notes"));

    // app://yuos-notes/note?id=ID opens Notes at that note, yuos-app://yuos-notes/new-note at a new one.
    QString first;
    for (const QString &argument : QApplication::arguments().mid(1)) {
        const QUrl url(argument);
        if (url.scheme() == "app") first = QUrlQuery(url).queryItemValue("id");
        else if (argument == "yuos-app://yuos-notes/new-note") first = "new";
    }

    QWebEngineProfile profile;
    profile.setHttpAcceptLanguage(language.tag);
    profile.installUrlSchemeHandler(kScheme, new Files(paths, &profile));
    int status = 0;
    {
        Bridge bridge(paths, &profile);
        bridge.show({}, first);
        status = QApplication::exec();
    }
    return status;
}

#include "main.moc"
