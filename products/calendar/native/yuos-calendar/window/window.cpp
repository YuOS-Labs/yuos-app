// The frame around Calendar's Web page. `src/window.rs` answers what the page asks.

#include <QApplication>
#include <QBuffer>
#include <QCloseEvent>
#include <QDir>
#include <QFile>
#include <QHash>
#include <QIcon>
#include <QJsonArray>
#include <QJsonDocument>
#include <QMainWindow>
#include <QMimeDatabase>
#include <QPalette>
#include <QPointer>
#include <QSettings>
#include <QUrl>
#include <QWebEnginePage>
#include <QWebEngineProfile>
#include <QWebEngineSettings>
#include <QWebEngineUrlRequestJob>
#include <QWebEngineUrlScheme>
#include <QWebEngineUrlSchemeHandler>
#include <QWebEngineView>
#include <QWindow>

namespace {

constexpr auto kScheme = "yuos-calendar";

using Call = void (*)(quint64 id, const char *name, const char *args);

class Window final : public QMainWindow {
public:
    Window(QWebEngineProfile *profile, const char *settings)
        : m_settings(QString::fromUtf8(settings), QSettings::IniFormat), m_view(new QWebEngineView(this)) {
        setWindowFlag(Qt::FramelessWindowHint);
        setMinimumSize(420, 480);
        resize(m_settings.value("size", QSize(1240, 800)).toSize());
        if (m_settings.value("maximized").toBool()) setWindowState(Qt::WindowMaximized);
        auto *page = new QWebEnginePage(profile, m_view);
        const bool dark = palette().color(QPalette::Window).lightness() < 128;
        page->setBackgroundColor(dark ? QColor("#111112") : QColor("#f3f3f2"));
        page->settings()->setAttribute(QWebEngineSettings::JavascriptCanAccessClipboard, true);
        connect(page, &QWebEnginePage::titleChanged, this, &QWidget::setWindowTitle);
        m_view->setPage(page);
        m_view->setContextMenuPolicy(Qt::NoContextMenu);
        setCentralWidget(m_view);
        m_view->load(QUrl(QString("%1://app/index.html").arg(kScheme)));
    }

    void act(const QString &action) {
        if (action == "move") windowHandle()->startSystemMove();
        else if (action == "minimize") showMinimized();
        else if (action == "maximize") isMaximized() ? showNormal() : showMaximized();
        else if (action == "close") close();
    }

    void open(const QString &link, const QByteArray &token) {
        if (!token.isEmpty()) qputenv("XDG_ACTIVATION_TOKEN", token);
        if (isMinimized()) setWindowState(windowState() & ~Qt::WindowMinimized);
        show();
        windowHandle()->requestActivate();
        if (link.isEmpty()) return;
        const QByteArray text = QJsonDocument(QJsonArray{link}).toJson(QJsonDocument::Compact);
        m_view->page()->runJavaScript("YuOsApp.window.open(..." + QString::fromUtf8(text) + ")");
    }

protected:
    void closeEvent(QCloseEvent *event) override {
        m_settings.setValue("maximized", isMaximized());
        if (!isMaximized()) m_settings.setValue("size", size());
        QMainWindow::closeEvent(event);
    }

private:
    QSettings m_settings;
    QWebEngineView *m_view;
};

QPointer<Window> window;

// Serves the page's files, and passes on what it asks under `/call/`.
class Pages final : public QWebEngineUrlSchemeHandler {
public:
    Pages(const char *web, const char *shared, const char *client, Call call, QObject *parent)
        : QWebEngineUrlSchemeHandler(parent), m_web(web), m_shared(shared), m_client(client), m_call(call) {}

    void requestStarted(QWebEngineUrlRequestJob *job) override {
        const QUrl url = job->requestUrl();
        const QString path = QDir::cleanPath(url.path()).mid(1);
        if (path.startsWith("call/window.frame.")) {
            answer(job, "application/json", "{}");
            window->act(path.mid(18));
        } else if (path.startsWith("call/")) {
            m_jobs.insert(++m_count, job);
            m_call(m_count, path.mid(5).toUtf8().constData(),
                   QByteArray::fromPercentEncoding(url.query(QUrl::FullyEncoded).toUtf8()).constData());
        } else if (path == "shared/client.js") {
            answer(job, "text/javascript", m_client);
        } else {
            QFile file(path.startsWith("shared/") ? m_shared + path.mid(6) : m_web + "/" + path);
            const QString type = QMimeDatabase().mimeTypeForFile(path, QMimeDatabase::MatchExtension).name();
            if (path.startsWith("..") || !file.open(QIODevice::ReadOnly)) job->fail(QWebEngineUrlRequestJob::UrlNotFound);
            else answer(job, type.toUtf8(), file.readAll());
        }
    }

    void reply(quint64 id, const QByteArray &payload) {
        if (const auto job = m_jobs.take(id)) answer(job, "application/json", payload);
    }

private:
    static void answer(QWebEngineUrlRequestJob *job, const QByteArray &type, const QByteArray &body) {
        auto *buffer = new QBuffer(job);
        buffer->setData(body);
        job->reply(type, buffer);
    }

    QString m_web;
    QString m_shared;
    QByteArray m_client;
    Call m_call;
    QHash<quint64, QPointer<QWebEngineUrlRequestJob>> m_jobs;
    quint64 m_count = 0;
};

QPointer<Pages> pages;

} // namespace

// Any thread may call these two.
extern "C" void calendar_reply(quint64 id, const char *payload) {
    QMetaObject::invokeMethod(qApp, [id, payload = QByteArray(payload)] {
        if (pages) pages->reply(id, payload);
    });
}

extern "C" void calendar_open(const char *link, const char *token) {
    QMetaObject::invokeMethod(qApp, [link = QString::fromUtf8(link), token = QByteArray(token)] {
        if (window) window->open(link, token);
    });
}

extern "C" int calendar_window(char *program, const char *web, const char *shared, const char *client,
                               const char *settings, Call call) {
    QWebEngineUrlScheme scheme(kScheme);
    scheme.setSyntax(QWebEngineUrlScheme::Syntax::Host);
    scheme.setFlags(QWebEngineUrlScheme::SecureScheme | QWebEngineUrlScheme::LocalScheme
                    | QWebEngineUrlScheme::LocalAccessAllowed);
    QWebEngineUrlScheme::registerScheme(scheme);

    int argc = 1;
    char *argv[] = {program, nullptr};
    QApplication app(argc, argv);
    QApplication::setApplicationName("Calendar");
    QApplication::setDesktopFileName("com.yuos.Calendar");
    QApplication::setWindowIcon(QIcon::fromTheme("com.yuos.Calendar"));

    QWebEngineProfile profile;
    pages = new Pages(web, shared, client, call, &profile);
    profile.installUrlSchemeHandler(kScheme, pages);
    Window frame(&profile, settings);
    window = &frame;
    frame.show();
    return QApplication::exec();
}
