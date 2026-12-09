package gateway

import (
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

func TestDocumentationAccess(t *testing.T) {
	f := setup(t, "/run/absent.sock")
	if _, err := f.g.Store.DB.Exec("UPDATE workspaces SET ready=0"); err != nil {
		t.Fatal(err)
	}
	f.g.docsDir = t.TempDir()
	if err := os.WriteFile(filepath.Join(f.g.docsDir, "index.html"), []byte("FEAM docs"), 0644); err != nil {
		t.Fatal(err)
	}
	user := f.accounts[4].Email
	host := f.g.Config.PortalHost
	for _, tc := range []struct {
		method, host, path, email, aud string
		code                           int
	}{
		{"GET", host, "/docs", user, "portal", 308},
		{"GET", host, "/docs/?q=Ottawa", user, "portal", 200},
		{"HEAD", host, "/docs/index.html", user, "portal", 200},
		{"POST", host, "/docs/", user, "portal", 405},
		{"GET", host, "/docs/", "", "portal", 401},
		{"GET", host, "/docs/", user, "workspace", 401},
		{"GET", host, "/docs/", "unknown@example.invalid", "portal", 403},
		{"GET", host, "/docs/absent", user, "portal", 404},
		{"GET", host, "/docs/../state", user, "portal", 400},
		{"GET", host, "/docs/%2e%2e/state", user, "portal", 400},
		{"GET", f.g.Config.AdminHost, "/docs/", f.accounts[0].Email, "admin", 404},
	} {
		w := httptest.NewRecorder()
		f.g.ServeHTTP(w, request(f, tc.method, tc.host, tc.path, tc.email, tc.aud, ""))
		if w.Code != tc.code {
			t.Errorf("%s %s %s got %d want %d", tc.method, tc.host, tc.path, w.Code, tc.code)
		}
		if tc.method == "HEAD" && w.Body.Len() != 0 {
			t.Fatal("HEAD returned a body")
		}
	}
	w := httptest.NewRecorder()
	f.g.ServeHTTP(w, request(f, "GET", f.workspaces[0].Hostname, "/docs/", f.accounts[4].Email, "workspace", ""))
	if w.Code == 200 {
		t.Fatal("workspace host served documentation")
	}
	f.g.docsDir = filepath.Join(t.TempDir(), "missing")
	for _, tc := range []struct {
		path string
		code int
	}{{"/docs/", 503}, {"/", 200}} {
		w := httptest.NewRecorder()
		f.g.ServeHTTP(w, request(f, "GET", host, tc.path, user, "portal", ""))
		if w.Code != tc.code {
			t.Fatalf("%s: %d", tc.path, w.Code)
		}
	}
}

func TestPortalDocumentationBrowser(t *testing.T) {
	site := os.Getenv("FEAM_DOCS_BROWSER_SITE")
	if site == "" {
		t.Skip("set FEAM_DOCS_BROWSER_SITE to the built bundle to run Chromium")
	}
	f := setup(t, "/run/absent.sock")
	if _, err := f.g.Store.DB.Exec("UPDATE workspaces SET ready=0"); err != nil {
		t.Fatal(err)
	}
	f.g.docsDir = site
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		r.Host = f.g.Config.PortalHost
		r.Header.Set("Cf-Access-Jwt-Assertion", f.accounts[4].Email+"|portal")
		f.g.ServeHTTP(w, r)
	}))
	defer server.Close()
	cmd := exec.Command("python", "../../../demo_site/browser_test.py", server.URL)
	if out, err := cmd.CombinedOutput(); err != nil {
		t.Fatal(err, strings.TrimSpace(string(out)))
	}
}
