# frozen_string_literal: true
# net/http/responses from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

module Net

  class HTTPUnknownResponse < HTTPResponse
    HAS_BODY = true
    EXCEPTION_TYPE = HTTPError                  #
  end

  class HTTPInformation < HTTPResponse
    HAS_BODY = false
    EXCEPTION_TYPE = HTTPError                  #
  end

  class HTTPSuccess < HTTPResponse
    HAS_BODY = true
    EXCEPTION_TYPE = HTTPError                  #
  end

  class HTTPRedirection < HTTPResponse
    HAS_BODY = true
    EXCEPTION_TYPE = HTTPRetriableError         #
  end

  class HTTPClientError < HTTPResponse
    HAS_BODY = true
    EXCEPTION_TYPE = HTTPClientException        #
  end

  class HTTPServerError < HTTPResponse
    HAS_BODY = true
    EXCEPTION_TYPE = HTTPFatalError             #
  end

  class HTTPContinue < HTTPInformation
    HAS_BODY = false
  end

  class HTTPSwitchProtocol < HTTPInformation
    HAS_BODY = false
  end

  class HTTPProcessing < HTTPInformation
    HAS_BODY = false
  end

  class HTTPEarlyHints < HTTPInformation
    HAS_BODY = false
  end

  class HTTPOK < HTTPSuccess
    HAS_BODY = true
  end

  class HTTPCreated < HTTPSuccess
    HAS_BODY = true
  end

  class HTTPAccepted < HTTPSuccess
    HAS_BODY = true
  end

  class HTTPNonAuthoritativeInformation < HTTPSuccess
    HAS_BODY = true
  end

  class HTTPNoContent < HTTPSuccess
    HAS_BODY = false
  end

  class HTTPResetContent < HTTPSuccess
    HAS_BODY = false
  end

  class HTTPPartialContent < HTTPSuccess
    HAS_BODY = true
  end

  class HTTPMultiStatus < HTTPSuccess
    HAS_BODY = true
  end

  class HTTPAlreadyReported < HTTPSuccess
    HAS_BODY = true
  end

  class HTTPIMUsed < HTTPSuccess
    HAS_BODY = true
  end

  class HTTPMultipleChoices < HTTPRedirection
    HAS_BODY = true
  end
  HTTPMultipleChoice = HTTPMultipleChoices

  class HTTPMovedPermanently < HTTPRedirection
    HAS_BODY = true
  end

  class HTTPFound < HTTPRedirection
    HAS_BODY = true
  end
  HTTPMovedTemporarily = HTTPFound

  class HTTPSeeOther < HTTPRedirection
    HAS_BODY = true
  end

  class HTTPNotModified < HTTPRedirection
    HAS_BODY = false
  end

  class HTTPUseProxy < HTTPRedirection
    HAS_BODY = false
  end

  class HTTPTemporaryRedirect < HTTPRedirection
    HAS_BODY = true
  end

  class HTTPPermanentRedirect < HTTPRedirection
    HAS_BODY = true
  end

  class HTTPBadRequest < HTTPClientError
    HAS_BODY = true
  end

  class HTTPUnauthorized < HTTPClientError
    HAS_BODY = true
  end

  class HTTPPaymentRequired < HTTPClientError
    HAS_BODY = true
  end

  class HTTPForbidden < HTTPClientError
    HAS_BODY = true
  end

  class HTTPNotFound < HTTPClientError
    HAS_BODY = true
  end

  class HTTPMethodNotAllowed < HTTPClientError
    HAS_BODY = true
  end

  class HTTPNotAcceptable < HTTPClientError
    HAS_BODY = true
  end

  class HTTPProxyAuthenticationRequired < HTTPClientError
    HAS_BODY = true
  end

  class HTTPRequestTimeout < HTTPClientError
    HAS_BODY = true
  end
  HTTPRequestTimeOut = HTTPRequestTimeout

  class HTTPConflict < HTTPClientError
    HAS_BODY = true
  end

  class HTTPGone < HTTPClientError
    HAS_BODY = true
  end

  class HTTPLengthRequired < HTTPClientError
    HAS_BODY = true
  end

  class HTTPPreconditionFailed < HTTPClientError
    HAS_BODY = true
  end

  class HTTPPayloadTooLarge < HTTPClientError
    HAS_BODY = true
  end
  HTTPRequestEntityTooLarge = HTTPPayloadTooLarge

  class HTTPURITooLong < HTTPClientError
    HAS_BODY = true
  end
  HTTPRequestURITooLong = HTTPURITooLong
  HTTPRequestURITooLarge = HTTPRequestURITooLong

  class HTTPUnsupportedMediaType < HTTPClientError
    HAS_BODY = true
  end

  class HTTPRangeNotSatisfiable < HTTPClientError
    HAS_BODY = true
  end
  HTTPRequestedRangeNotSatisfiable = HTTPRangeNotSatisfiable

  class HTTPExpectationFailed < HTTPClientError
    HAS_BODY = true
  end

  class HTTPMisdirectedRequest < HTTPClientError
    HAS_BODY = true
  end

  class HTTPUnprocessableEntity < HTTPClientError
    HAS_BODY = true
  end

  class HTTPLocked < HTTPClientError
    HAS_BODY = true
  end

  class HTTPFailedDependency < HTTPClientError
    HAS_BODY = true
  end

  class HTTPUpgradeRequired < HTTPClientError
    HAS_BODY = true
  end

  class HTTPPreconditionRequired < HTTPClientError
    HAS_BODY = true
  end

  class HTTPTooManyRequests < HTTPClientError
    HAS_BODY = true
  end

  class HTTPRequestHeaderFieldsTooLarge < HTTPClientError
    HAS_BODY = true
  end

  class HTTPUnavailableForLegalReasons < HTTPClientError
    HAS_BODY = true
  end

  class HTTPInternalServerError < HTTPServerError
    HAS_BODY = true
  end

  class HTTPNotImplemented < HTTPServerError
    HAS_BODY = true
  end

  class HTTPBadGateway < HTTPServerError
    HAS_BODY = true
  end

  class HTTPServiceUnavailable < HTTPServerError
    HAS_BODY = true
  end

  class HTTPGatewayTimeout < HTTPServerError
    HAS_BODY = true
  end
  HTTPGatewayTimeOut = HTTPGatewayTimeout

  class HTTPVersionNotSupported < HTTPServerError
    HAS_BODY = true
  end

  class HTTPVariantAlsoNegotiates < HTTPServerError
    HAS_BODY = true
  end

  class HTTPInsufficientStorage < HTTPServerError
    HAS_BODY = true
  end

  class HTTPLoopDetected < HTTPServerError
    HAS_BODY = true
  end

  class HTTPNotExtended < HTTPServerError
    HAS_BODY = true
  end

  class HTTPNetworkAuthenticationRequired < HTTPServerError
    HAS_BODY = true
  end

end

class Net::HTTPResponse
  CODE_CLASS_TO_OBJ = {
    '1' => Net::HTTPInformation,
    '2' => Net::HTTPSuccess,
    '3' => Net::HTTPRedirection,
    '4' => Net::HTTPClientError,
    '5' => Net::HTTPServerError
  }.freeze
  CODE_TO_OBJ = {
    '100' => Net::HTTPContinue,
    '101' => Net::HTTPSwitchProtocol,
    '102' => Net::HTTPProcessing,
    '103' => Net::HTTPEarlyHints,

    '200' => Net::HTTPOK,
    '201' => Net::HTTPCreated,
    '202' => Net::HTTPAccepted,
    '203' => Net::HTTPNonAuthoritativeInformation,
    '204' => Net::HTTPNoContent,
    '205' => Net::HTTPResetContent,
    '206' => Net::HTTPPartialContent,
    '207' => Net::HTTPMultiStatus,
    '208' => Net::HTTPAlreadyReported,
    '226' => Net::HTTPIMUsed,

    '300' => Net::HTTPMultipleChoices,
    '301' => Net::HTTPMovedPermanently,
    '302' => Net::HTTPFound,
    '303' => Net::HTTPSeeOther,
    '304' => Net::HTTPNotModified,
    '305' => Net::HTTPUseProxy,
    '307' => Net::HTTPTemporaryRedirect,
    '308' => Net::HTTPPermanentRedirect,

    '400' => Net::HTTPBadRequest,
    '401' => Net::HTTPUnauthorized,
    '402' => Net::HTTPPaymentRequired,
    '403' => Net::HTTPForbidden,
    '404' => Net::HTTPNotFound,
    '405' => Net::HTTPMethodNotAllowed,
    '406' => Net::HTTPNotAcceptable,
    '407' => Net::HTTPProxyAuthenticationRequired,
    '408' => Net::HTTPRequestTimeout,
    '409' => Net::HTTPConflict,
    '410' => Net::HTTPGone,
    '411' => Net::HTTPLengthRequired,
    '412' => Net::HTTPPreconditionFailed,
    '413' => Net::HTTPPayloadTooLarge,
    '414' => Net::HTTPURITooLong,
    '415' => Net::HTTPUnsupportedMediaType,
    '416' => Net::HTTPRangeNotSatisfiable,
    '417' => Net::HTTPExpectationFailed,
    '421' => Net::HTTPMisdirectedRequest,
    '422' => Net::HTTPUnprocessableEntity,
    '423' => Net::HTTPLocked,
    '424' => Net::HTTPFailedDependency,
    '426' => Net::HTTPUpgradeRequired,
    '428' => Net::HTTPPreconditionRequired,
    '429' => Net::HTTPTooManyRequests,
    '431' => Net::HTTPRequestHeaderFieldsTooLarge,
    '451' => Net::HTTPUnavailableForLegalReasons,

    '500' => Net::HTTPInternalServerError,
    '501' => Net::HTTPNotImplemented,
    '502' => Net::HTTPBadGateway,
    '503' => Net::HTTPServiceUnavailable,
    '504' => Net::HTTPGatewayTimeout,
    '505' => Net::HTTPVersionNotSupported,
    '506' => Net::HTTPVariantAlsoNegotiates,
    '507' => Net::HTTPInsufficientStorage,
    '508' => Net::HTTPLoopDetected,
    '510' => Net::HTTPNotExtended,
    '511' => Net::HTTPNetworkAuthenticationRequired,
  }.freeze
end
