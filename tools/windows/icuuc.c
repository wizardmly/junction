/* Windows 10 1903 and later have icuuc.dll, Wine doesn't. Junction only
 * imports u_strlen from it (through the `windows` crate). */
__declspec(dllexport) int u_strlen(const unsigned short *s) {
    int n = 0;
    while (s[n]) n++;
    return n;
}
