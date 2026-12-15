#include <apple_auth/client_c_api.h>
#include <apple_auth/core.hpp>

#include <algorithm>
#include <array>
#include <cstdint>
#include <cstring>
#include <memory>

using namespace apple_auth;

struct aauth_sap_session {
    SapSession value;
};

namespace {
thread_local std::array<char, 512> sap_last_error{};

void set_sap_error(const char* message) noexcept {
    const auto size = std::min(std::strlen(message), sap_last_error.size() - 1);
    std::copy_n(message, size, sap_last_error.begin());
    sap_last_error[size] = '\0';
}

template <class Operation> aauth_status sap_guard(Operation&& operation) noexcept {
    try {
        sap_last_error[0] = '\0';
        operation();
        return AAUTH_OK;
    } catch (const apple_auth::Error& error) {
        set_sap_error(error.what());
        return static_cast<aauth_status>(error.code());
    } catch (const std::exception& error) {
        set_sap_error(error.what());
        return AAUTH_INTERNAL_ERROR;
    } catch (...) {
        set_sap_error("Unknown SAP failure");
        return AAUTH_INTERNAL_ERROR;
    }
}

void copy_sap_buffer(ByteView bytes, aauth_client_buffer* output) {
    if (!output) {
        throw apple_auth::Error(ErrorCode::invalid_argument, "Null output buffer");
    }
    auto data = bytes.empty() ? nullptr : std::make_unique<std::uint8_t[]>(bytes.size());
    if (!bytes.empty()) {
        std::copy(bytes.begin(), bytes.end(), data.get());
    }
    *output = {data.release(), bytes.size()};
}
}

extern "C" {

const char* aauth_sap_last_error(void) {
    return sap_last_error.data();
}

aauth_status aauth_sap_session_create(const std::uint8_t* cert,
                                      std::size_t cert_size,
                                      std::uint32_t platform,
                                      aauth_sap_session** output) {
    return sap_guard([&] {
        if (!cert || cert_size == 0 || !output) {
            throw apple_auth::Error(ErrorCode::invalid_argument, "Invalid SAP create argument");
        }
        const auto sap_platform = static_cast<SapPlatform>(platform);
        auto session = std::make_unique<aauth_sap_session>(
            aauth_sap_session{SapSession(ByteView(cert, cert_size), sap_platform)});
        *output = session.release();
    });
}

void aauth_sap_session_free(aauth_sap_session* session) {
    delete session;
}

aauth_status aauth_sap_session_request(const aauth_sap_session* session,
                                       aauth_client_buffer* output) {
    return sap_guard([&] {
        if (!session || !output) {
            throw apple_auth::Error(ErrorCode::invalid_argument, "Invalid SAP request argument");
        }
        copy_sap_buffer(session->value.request(), output);
    });
}

aauth_status aauth_sap_session_finish(aauth_sap_session* session,
                                      const std::uint8_t* reply,
                                      std::size_t reply_size) {
    return sap_guard([&] {
        if (!session || !reply || reply_size == 0) {
            throw apple_auth::Error(ErrorCode::invalid_argument, "Invalid SAP finish argument");
        }
        session->value.finish(ByteView(reply, reply_size));
    });
}

aauth_status aauth_sap_session_sign(const aauth_sap_session* session,
                                    const std::uint8_t* body,
                                    std::size_t body_size,
                                    aauth_client_buffer* output) {
    return sap_guard([&] {
        if (!session || !output || (body_size > 0 && !body)) {
            throw apple_auth::Error(ErrorCode::invalid_argument, "Invalid SAP sign argument");
        }
        const auto sig = session->value.sign(ByteView(body, body_size));
        copy_sap_buffer(sig, output);
    });
}

}
